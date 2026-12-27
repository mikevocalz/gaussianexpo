import { File } from 'expo-file-system';
import { useEffect, useMemo } from 'react';
import { Button, Image, ScrollView, Text } from 'react-native';
import { createStore, useStore } from 'zustand';
import { connect, origin, useCompanion } from '../companionStore';
import { CAPTURE_STEPS } from './steps';
import { buildTransferManifest, personaRequest, uploadCaptureBundle, type CaptureSampleRef } from './transfer';

interface Selection {
  samples: CaptureSampleRef[];
  index: number;
  busy: boolean;
  message: string;
  review?: string;
}

export function Capture() {
  const store = useMemo(() => createStore<Selection>(() => ({
    samples: [], index: 0, busy: false, message: '',
  })), []);
  const { samples, index, busy, message, review } = useStore(store);
  const token = useCompanion(s => s.token);
  const step = CAPTURE_STEPS[index];
  const update = store.setState;
  const controller = useMemo(() => new AbortController(), []);
  useEffect(() => () => controller.abort(), [controller]);
  const finish = () => {
    useCompanion.setState({ importing: false });
    void connect();
  };
  async function run(work: (signal: AbortSignal) => Promise<void>) {
    if (store.getState().busy) return;
    update({ busy: true, message: '' });
    const timeout = new AbortController();
    const cancel = () => timeout.abort();
    controller.signal.addEventListener('abort', cancel);
    const timer = setTimeout(cancel, 180000);
    try { await work(timeout.signal); }
    catch (error) { update({ message: String(error) }); }
    finally {
      clearTimeout(timer);
      controller.signal.removeEventListener('abort', cancel);
      update({ busy: false });
    }
  }
  async function submit(signal: AbortSignal) {
    update({ message: 'Uploading selected photos…' });
    const receipt = await uploadCaptureBundle(origin + '/capture', buildTransferManifest(Date.now(), samples), samples, token, signal);
    if (!receipt.acknowledgement) throw new Error(receipt.error || 'Upload failed');
    const base = origin + '/personas/' + receipt.acknowledgement;
    update({ message: 'Fitting Body v4…' });
    for (;;) {
      const state = await personaRequest(base, token, signal, 'status');
      if (state === 'review') return update({ review: base, message: '' });
      if (state !== 'processing') throw new Error('Fit failed. Check lighting and both turns.');
      await new Promise(resolve => setTimeout(resolve, 1200));
    }
  }
  return <ScrollView style={{ backgroundColor: '#101014' }} contentContainerStyle={{ padding: 32, paddingTop: 80, gap: 20 }}>
    <Text style={{ color: 'white', fontSize: 24 }}>{review ? 'Review your fit' : step?.prompt ?? 'Review selected photos'}</Text>
    {review ? <>
      <Image style={{ width: '100%', aspectRatio: 1 }} source={{ uri: review + '/preview.png', headers: { Authorization: 'Bearer ' + token }, cache: 'reload' }} />
      <Button disabled={busy} title="Save persona" onPress={() => void run(async signal => {
        await personaRequest(review, token, signal, 'save', { warmth: 0, brightness: 0, touchUp: false, backgroundFill: '' });
        finish();
      })} />
    </> : step ? <>
      <Text style={{ color: 'white' }}>Choose an evenly lit JPEG from Files. Include your hairline, both ears if visible, and the bottom of your chin. If practical, capture without reflective glasses to keep your eyes visible.</Text>
      <Button disabled={busy} title={'Choose ' + step.label} onPress={() => void run(async () => {
        const picked = await File.pickFileAsync({ mimeTypes: ['image/jpeg'] });
        if (!picked.canceled) update({ samples: [...samples, { stepId: step.id, filePath: picked.result.uri }], index: index+1 });
      })} />
      {step.skippable && <Button disabled={busy} title="Skip" onPress={() => update({ index: index+1 })} />}
    </> : <>
      {samples.map(s => <Text style={{ color: 'white' }} key={s.stepId}>{s.stepId.replace(/_/g, ' ')}</Text>)}
      <Text style={{ color: 'white' }}>Send these photos to {origin} for fitting? The receiver removes source photos after fitting and retains saved avatars until deletion.</Text>
      <Button disabled={busy} title="Upload and fit" onPress={() => void run(submit)} />
    </>}
    {!review && index > 0 && <Button disabled={busy} title="Start over" onPress={() => update({ samples: [], index: 0, message: '' })} />}
    <Button disabled={busy} title="Discard" onPress={() => void run(async signal => {
      if (review) await personaRequest(review, token, signal, 'discard');
      finish();
    })} />
    <Text style={{ color: 'white' }}>{message}</Text>
  </ScrollView>;
}
