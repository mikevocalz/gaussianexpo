import { Companion } from './Companion';
import { configured } from './companionStore';
import { create } from 'zustand';
import { Studio } from './guided/Studio';
import { StatusBar } from 'expo-status-bar';
import { GaussianView, type Camera } from 'gaussianexpo';
import { useEffect } from 'react';
import { Pressable, StyleSheet, Text, View } from 'react-native';
import { useExample } from './store';

const CAMERA: Camera = {
  position: { x: 0, y: 1.45, z: 2.2 },
  target: { x: 0, y: 1.38, z: 0 },
  verticalFovRadians: 0.8,
  nearM: 0.05,
  farM: 10,
};

const useMode = create(() => ({ studio: false }));
export function App() {
  const studio = useMode((state) => state.studio);
  if (configured) return <Companion showBustGlow />;
  return studio ? <Studio close={() => useMode.setState({ studio: false })} /> : <Demo />;
}

function Demo() {
  const { persona, isDrawn, error, areHandsVisible, start, setDrawn, fail, toggleHands } = useExample();
  useEffect(start, [start]);

  const splatCount = persona?.scene.splatCount.toLocaleString();
  const status = error ?? (isDrawn ? `${splatCount} splats` : 'Loading persona…');

  return (
    <View style={styles.screen}>
      <StatusBar style="light" />
      <GaussianView
        style={StyleSheet.absoluteFill}
        accessibilityRole="image"
        accessibilityLabel="Animated mannequin persona"
        scene={persona?.scene}
        camera={CAMERA}
        onReady={setDrawn}
        onError={(error) => fail(error.message)}
      />
      <Pressable
        accessibilityRole="button"
        style={[styles.button, { position: 'absolute', top: 64, right: 20 }]}
        onPress={() => useMode.setState({ studio: true })}
      >
        <Text style={styles.buttonText}>Avatar Studio</Text>
      </Pressable>
      <View style={styles.footer}>
        <Text accessibilityLiveRegion="polite" style={[styles.status, error && styles.error]}>
          {status}
        </Text>
        <Pressable
          accessibilityRole="button"
          disabled={!isDrawn}
          onPress={toggleHands}
          style={({ pressed }) => [styles.button, (pressed || !isDrawn) && styles.dimmed]}
        >
          <Text style={styles.buttonText}>{areHandsVisible ? 'Hide hands' : 'Show hands'}</Text>
        </Pressable>
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  screen: { flex: 1, backgroundColor: '#101014' },
  footer: {
    position: 'absolute',
    bottom: 48,
    left: 24,
    right: 24,
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    gap: 16,
  },
  status: { flexShrink: 1, color: '#c9c9d1', fontSize: 15 },
  error: { color: '#ff9a8a' },
  button: {
    minHeight: 44,
    justifyContent: 'center',
    paddingHorizontal: 18,
    borderRadius: 8,
    backgroundColor: '#f2f2f5',
  },
  dimmed: { opacity: 0.5 },
  buttonText: { color: '#101014', fontSize: 15, fontWeight: '600' },
});
