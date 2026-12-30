import { useEffect } from 'react';
import { ScrollView, Text, TextInput, View, Switch, StyleSheet } from 'react-native';
import { GaussianView } from 'gaussianexpo';
import { Action } from './Action';
import { approved, review } from './review';
import { approve, build, discard, exit, set, useSession } from './session';
function Preview() {
  const { preview, checks, ready } = useSession();
  useEffect(() => {
    if (!ready || !preview) return;
    // Samples come precomputed from the sidecar. No JS vertex or expression math.
    const frame = new Float32Array(68);
    const start = Date.now();
    const id = setInterval(() => {
      // The session disposes a preview as soon as it stops holding it, before React clears this timer.
      if (useSession.getState().preview !== preview) return;
      const offset = (Math.floor((Date.now() - start) / 100) % 600) * 68;
      frame.set(preview.track.subarray(offset, offset + 68));
      preview.avatar.rig.commitFrame({ expression: frame.buffer });
    }, 100);
    return () => clearInterval(id);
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
        onError={(error) => set({ error: error.message, ready: false })}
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
      <Action title="Reject and return to capture" onPress={() => discard()} />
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
        <Text style={s.copy}>{busy}</Text>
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
                placeholderTextColor="#97a9b3"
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
                placeholderTextColor="#97a9b3"
                onChangeText={(token) => set({ token })}
              />
              <Action title="Load animated preview" onPress={build} />
            </>
          )}
          {phase === 'preview' && <Preview />}
          {phase === 'saved' && <Text style={s.title}>Saved on your private server</Text>}
          <Action title="Return to demo" onPress={close} />
        </>
      )}
    </ScrollView>
  );
}
const s = StyleSheet.create({
  screen: { flex: 1, backgroundColor: '#10151d' },
  panel: { paddingHorizontal: 22, paddingTop: 70, paddingBottom: 54, gap: 18 },
  tag: { color: '#8ce6bf', letterSpacing: 2, fontSize: 12 },
  title: { fontSize: 30, fontWeight: '700', color: 'white' },
  copy: { color: '#cedbe4', fontSize: 16, lineHeight: 23, flexShrink: 1 },
  error: { color: '#ffaa8a', fontSize: 16 },
  row: { flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', gap: 12 },
  input: { fontSize: 16, backgroundColor: '#202c39', color: 'white', padding: 15, borderRadius: 14 },
  grid: { flexDirection: 'row', flexWrap: 'wrap', gap: 12 },
});
