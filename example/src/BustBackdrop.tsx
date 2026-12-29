import { Image, StyleSheet, View } from 'react-native';

const halo = require('../assets/persona-bust-halo.png');

/** Decorative screen-space light, calibrated for the companion's fixed portrait camera. */
export function BustBackdrop() {
  return (
    <View pointerEvents="none" accessible={false} style={styles.backdrop}>
      <Image accessible={false} source={halo} fadeDuration={0} resizeMode="stretch" style={styles.halo} />
    </View>
  );
}

const styles = StyleSheet.create({
  backdrop: {
    position: 'absolute',
    top: '54%',
    left: 0,
    right: 0,
    height: '14%',
    alignItems: 'center',
    overflow: 'hidden',
  },
  halo: { height: '100%', aspectRatio: 4 },
});
