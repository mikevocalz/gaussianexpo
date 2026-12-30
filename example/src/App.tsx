import { Companion } from './Companion';
import { configured } from './companionStore';
import { create } from 'zustand';
import { Studio } from './guided/Studio';
import { StatusBar } from 'expo-status-bar';
import { GaussianView, type Camera } from 'gaussianexpo';
import { useEffect } from 'react';
import { StyleSheet, Text, View } from 'react-native';
import { useExample } from './store';
import { Action } from './ui/Action';
import { layout, space, type } from './ui/theme';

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
    <View style={layout.screen}>
      <StatusBar style="light" />
      <GaussianView
        style={StyleSheet.absoluteFill}
        accessibilityRole="image"
        accessibilityLabel="Animated mannequin persona"
        scene={persona?.scene}
        camera={CAMERA}
        onReady={setDrawn}
        onError={fail}
      />
      <View style={styles.header}>
        <Action title="Avatar Studio" onPress={() => useMode.setState({ studio: true })} />
      </View>
      <View style={styles.footer}>
        <Text accessibilityLiveRegion="polite" style={[type.muted, styles.status, error && type.error]}>
          {status}
        </Text>
        <Action
          title={areHandsVisible ? 'Hide hands' : 'Show hands'}
          busy={!isDrawn && !error}
          disabled={!isDrawn}
          onPress={toggleHands}
        />
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  header: { position: 'absolute', top: 64, right: space.lg - 4 },
  footer: {
    position: 'absolute',
    bottom: 48,
    left: space.lg,
    right: space.lg,
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    gap: space.md,
  },
  status: { flexShrink: 1 },
});
