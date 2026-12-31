import { File } from 'expo-file-system';
import { useEffect, useMemo } from 'react';
import { Image, ScrollView, Text, View } from 'react-native';
import { createStore, useStore } from 'zustand';
import { connect, origin, useCompanion } from '../companionStore';
import { Action } from '../ui/Action';
import { explain, HttpError, Shown } from '../ui/copy';
import { color, layout, radius, space, type } from '../ui/theme';
import { CAPTURE_STEPS } from './steps';
import { buildTransferManifest, GENDERS, personaRequest, uploadCaptureBundle, type CaptureSampleRef, type Gender } from './transfer';

/** Where the flow is. `choose` walks CAPTURE_STEPS; the rest follow in order. */
type Stage = 'choose' | 'gender' | 'consent' | 'uploading' | 'fitting' | 'failed' | 'review';

interface Selection {
  samples: CaptureSampleRef[];
  index: number;
  stage: Stage;
  /** Selects male or female hands for the persona. Required before sending. */
  gender?: Gender;
  busy: boolean;
  message: string;
  review?: string;
}

const FIT_FAILED = 'We couldn\'t build a persona from these photos. Even, front-facing light and both head turns usually fix it.';

export function Capture() {
  const store = useMemo(() => createStore<Selection>(() => ({
    samples: [], index: 0, stage: 'choose', busy: false, message: '',
  })), []);
  const { samples, index, stage, gender, busy, message, review } = useStore(store);
  const token = useCompanion(s => s.token);
  const step = CAPTURE_STEPS[index];
  const update = store.setState;
  const controller = useMemo(() => new AbortController(), []);
  useEffect(() => () => controller.abort(), [controller]);
  const finish = () => {
    useCompanion.setState({ importing: false });
    void connect();
  };
  async function run(work: (signal: AbortSignal) => Promise<void>, fallback: string) {
    if (store.getState().busy) return;
    update({ busy: true, message: '' });
    const timeout = new AbortController();
    const cancel = () => timeout.abort();
    controller.signal.addEventListener('abort', cancel);
    const timer = setTimeout(cancel, 180000);
    try { await work(timeout.signal); }
    catch (error) { update({ message: explain(error, fallback) }); }
    finally {
      clearTimeout(timer);
      controller.signal.removeEventListener('abort', cancel);
      update({ busy: false });
    }
  }
  async function submit(signal: AbortSignal) {
    const chosen = store.getState().gender;
    if (!chosen) {
      update({ stage: 'gender' });
      throw new Shown('Choose a gender before sending.');
    }
    update({ stage: 'uploading' });
    try {
      const manifest = buildTransferManifest(Date.now(), samples, chosen);
      const receipt = await uploadCaptureBundle(origin + '/capture', manifest, samples, token, signal);
      if (!receipt.ok) throw receipt.status ? new HttpError(receipt.status) : receipt.cause;
      const base = origin + '/personas/' + receipt.acknowledgement;
      update({ stage: 'fitting' });
      for (;;) {
        const state = await personaRequest(base, token, signal, 'status');
        if (state === 'review') return update({ review: base, stage: 'review' });
        if (state !== 'processing') return update({ stage: 'failed' });
        await new Promise(resolve => setTimeout(resolve, 1200));
      }
    } catch (error) {
      update({ stage: 'consent' });
      throw error;
    }
  }
  const startOver = () => update({ samples: [], index: 0, stage: 'choose', gender: undefined, message: '', review: undefined });
  const discard = () => void run(async signal => {
    if (review) await personaRequest(review, token, signal, 'discard');
    finish();
  }, "Couldn't delete this persona. Try again.");

  return <ScrollView style={layout.screen} contentContainerStyle={layout.scroll}>
    {stage === 'choose' && step && <>
      <Text style={type.muted}>Photo {index + 1} of {CAPTURE_STEPS.length}{step.skippable ? ', optional' : ''}</Text>
      <Text accessibilityRole="header" style={type.title}>{step.prompt}</Text>
      <Text style={type.body}>
        Choose an evenly lit JPEG from Files. Include your hairline, both ears if visible and the bottom of your chin.
        Take off reflective glasses if you can.
      </Text>
      <Action title={'Choose ' + step.label.toLowerCase() + ' photo'} busy={busy} onPress={() => void run(async () => {
        const picked = await File.pickFileAsync({ mimeTypes: ['image/jpeg'] });
        if (picked.canceled) return;
        const next = index + 1;
        update({ samples: [...samples, { stepId: step.id, filePath: picked.result.uri }], index: next, stage: next < CAPTURE_STEPS.length ? 'choose' : 'gender' });
      }, "Couldn't open that photo. Choose another JPEG.")} />
      {step.skippable && <Action variant="secondary" title="Skip this one" disabled={busy}
        onPress={() => update({ index: index + 1, stage: index + 1 < CAPTURE_STEPS.length ? 'choose' : 'gender' })} />}
    </>}

    {stage === 'gender' && <>
      <Text accessibilityRole="header" style={type.title}>Gender</Text>
      <Text style={type.body}>This picks male or female hands for your persona. They're toned to your skin from these photos.</Text>
      <View accessibilityRole="radiogroup" accessibilityLabel="Gender" style={{ gap: space.sm }}>
        {GENDERS.map(option => <Action key={option.value} title={option.label}
          variant={gender === option.value ? 'primary' : 'secondary'}
          hint={'Gives your persona ' + option.label.toLowerCase() + ' hands'} disabled={busy}
          onPress={() => update({ gender: option.value, stage: 'consent', message: '' })} />)}
      </View>
    </>}

    {stage === 'consent' && <>
      <Text accessibilityRole="header" style={type.title}>Send {samples.length} photos for fitting?</Text>
      <Text style={type.body}>They go to your receiver at {origin}, which builds your persona from them.</Text>
      <Text style={type.body}>The receiver deletes the photos after fitting. It keeps a saved persona until you delete it.</Text>
      <Text style={type.body}>Gender: {GENDERS.find(option => option.value === gender)?.label}</Text>
      <View style={{ gap: space.sm }}>
        <Action title="Send for fitting" busy={busy} disabled={!gender} onPress={() => void run(submit, "Couldn't send your photos. Try again.")} />
        <Action variant="secondary" title="Change gender" disabled={busy} onPress={() => update({ stage: 'gender' })} />
        <Action variant="secondary" title="Don't send" hint="Returns to your personas without sending" disabled={busy} onPress={finish} />
      </View>
    </>}

    {(stage === 'uploading' || stage === 'fitting') && <View accessibilityLiveRegion="polite" style={{ gap: space.sm }}>
      <Text style={type.muted}>Step {stage === 'uploading' ? 1 : 2} of 2</Text>
      <Text accessibilityRole="header" style={type.title}>{stage === 'uploading' ? 'Sending photos…' : 'Building your persona…'}</Text>
      <Text style={type.body}>{stage === 'uploading' ? 'Keep the app open.' : 'This usually takes a minute or two. Keep the app open.'}</Text>
      <Action variant="secondary" title="Working…" busy onPress={() => undefined} />
    </View>}

    {stage === 'failed' && <>
      <Text accessibilityRole="header" style={type.title}>That didn't work</Text>
      <Text style={type.body}>{FIT_FAILED}</Text>
      <Action title="Try again" hint="Asks again before sending the photos" disabled={busy} onPress={() => update({ stage: 'consent' })} />
      <Action variant="secondary" title="Choose different photos" disabled={busy} onPress={startOver} />
    </>}

    {stage === 'review' && review && <>
      <Text accessibilityRole="header" style={type.title}>Does this look like you?</Text>
      <Image accessibilityLabel="Preview of your fitted persona" style={{ width: '100%', aspectRatio: 1, borderRadius: radius.md, backgroundColor: color.surface }}
        source={{ uri: review + '/preview.png', headers: { Authorization: 'Bearer ' + token }, cache: 'reload' }} />
      <Text style={type.muted}>Saved personas stay on your receiver. Anyone with your receiver key can open them.</Text>
      <Action title="Save persona" busy={busy} onPress={() => void run(async signal => {
        await personaRequest(review, token, signal, 'save', { warmth: 0, brightness: 0, touchUp: false, backgroundFill: '' });
        finish();
      }, "Couldn't save this persona. Try again.")} />
      <Action variant="secondary" title="Retake photos" disabled={busy} onPress={() => void run(async signal => {
        await personaRequest(review, token, signal, 'discard');
        startOver();
      }, "Couldn't discard this fit. Try again.")} />
      <Action variant="danger" title="Delete" hint="Deletes this fit from the receiver" disabled={busy} onPress={discard} />
    </>}

    {(stage === 'gender' || (stage === 'choose' && index > 0)) && <Action variant="secondary" title="Start over" disabled={busy} onPress={startOver} />}
    {(stage === 'choose' || stage === 'gender' || stage === 'failed') && <Action variant="secondary" title="Cancel" disabled={busy} onPress={discard} />}
    {!!message && <Text accessibilityRole="alert" style={type.error}>{message}</Text>}
  </ScrollView>;
}

