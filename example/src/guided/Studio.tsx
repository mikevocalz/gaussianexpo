import { useEffect } from 'react';
import { ActivityIndicator, ScrollView, Text, TextInput, View, Switch, StyleSheet } from 'react-native';
import { GaussianView } from 'gaussianexpo';
import { Action } from '../ui/Action';
import { explain } from '../ui/copy';
import { color, layout, space, type } from '../ui/theme';
import { approved, review } from './review';
import { approve, build, discard, exit, set, useSession } from './session';
function Preview() {
  const { preview, checks, ready } = useSession();
  useEffect(() => {
    if (!ready || !preview) return;
    // The track plays as speech on the engine's clock; the driver adds blinks, gaze and breathing.
    const driver = preview.avatar.createDriver({
      speechTrack: { frames: preview.track.slice().buffer, framesPerSecond: 10 },
      idle: { seed: 1 },
    });
    const start = performance.now();
    let pass = 0;
    let handle = 0;
    const draw = (now: number) => {
      // The session disposes a preview, and with it the driver, before React cancels this frame.
      if (useSession.getState().preview !== preview) return;
      const elapsed = (now - start) / 1000;
      const loop = Math.floor(elapsed / 60);
      if (loop !== pass) {
        pass = loop;
        driver.reset();
      }
      driver.update({ timeSeconds: elapsed - loop * 60 });
      handle = requestAnimationFrame(draw);
    };
    handle = requestAnimationFrame(draw);
    return () => {
      cancelAnimationFrame(handle);
      driver.dispose();
    };
  }, [ready, preview]);
  return (
    <>
      <Text style={s.title}>Review your likeness</Text>
      <Text style={s.copy}>
        Compare with your original views. Check every item before saving. Return to captures if anything
        looks wrong.
      </Text>
      <GaussianView
        style={{ height: 350 }}
        accessibilityRole="image"
        accessibilityLabel="Preview of your captured head"
        scene={preview?.avatar.scene}
        onReady={() => set({ ready: true })}
        onError={(error) => set({ error: explain(error, "The preview stopped. Load it again."), ready: false })}
      />
      {review.map((line, i) => (
        <View key={line} style={s.row}>
          <Switch
            accessibilityLabel={line}
            value={checks[i]}
            onValueChange={(value) => set({ checks: checks.map((ok, j) => (j === i ? value : ok)) })}
          />
          <Text style={s.copy}>{line}</Text>
        </View>
      ))}
      <Action
        title="Approve and save privately"
        disabled={!approved(checks, ready)}
        onPress={approve}
      />
      <Action variant="danger" title="Reject and return to capture" onPress={() => discard()} />
    </>
  );
}

export function Studio({ close }: { close: () => void }) {
  const { url, token, phase, busy, error } = useSession();
  useEffect(() => () => exit(), []);
  return (
    <ScrollView style={s.screen} contentContainerStyle={s.panel} keyboardShouldPersistTaps="handled">
      <Text style={s.tag}>GAUSSIANEXPO / AVATAR STUDIO</Text>
      {!!error && (
        <Text accessibilityRole="alert" style={s.error}>
          {error}
        </Text>
      )}
      {busy ? (
        <View accessibilityLiveRegion="polite" accessibilityState={{ busy: true }} style={s.row}>
          <ActivityIndicator color={color.text} />
          <Text style={s.copy}>{busy}</Text>
        </View>
      ) : (
        <>
          {phase === 'setup' && (
            <>
              <Text style={s.title}>Review a capture</Text>
              <Text style={s.copy}>
                Finish all eight views and the guided video in Avatar Capture. Enter the same private
                server and token here.
              </Text>
              <TextInput
                accessibilityLabel="Server"
                value={url}
                placeholder="https://studio.example.org"
                autoCapitalize="none"
                autoCorrect={false}
                style={s.input}
                placeholderTextColor={color.placeholder}
                onChangeText={(url) => set({ url })}
              />
              <TextInput
                accessibilityLabel="Token"
                secureTextEntry
                value={token}
                placeholder="Private pairing token"
                autoCapitalize="none"
                autoCorrect={false}
                style={s.input}
                placeholderTextColor={color.placeholder}
                onChangeText={(token) => set({ token })}
              />
              <Action title="Load animated preview" onPress={build} />
            </>
          )}
          {phase === 'preview' && <Preview />}
          {phase === 'saved' && <Text style={s.title}>Saved on your private server</Text>}
          <Action variant="secondary" title="Return to demo" onPress={close} />
        </>
      )}
    </ScrollView>
  );
}
const s = StyleSheet.create({
  screen: layout.screen,
  panel: layout.scroll,
  tag: { color: color.textMuted, letterSpacing: 2, fontSize: 12 },
  title: type.title,
  copy: { ...type.body, color: color.textMuted, flexShrink: 1 },
  error: type.error,
  row: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', gap: space.md - 4 },
  input: layout.field,
  grid: { flexDirection: 'row', flexWrap: 'wrap', gap: space.md - 4 },
});
