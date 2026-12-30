import { BustBackdrop } from './BustBackdrop';
import { Capture } from './capture/Capture';
import { useEffect } from 'react';
import { GaussianView } from 'gaussianexpo';
import { ScrollView, StyleSheet, Text, TextInput, View } from 'react-native';
import { connect, disconnect, play, useCompanion } from './companionStore';
import { Action } from './ui/Action';
import { explain } from './ui/copy';
import { color, layout, space, type } from './ui/theme';

const spoken = (step: string | undefined) => step?.replace(/_/g, ' ');

export function Companion({ showBustGlow = false }: { showBustGlow?: boolean }) {
  const { importing, token, ids, message, selected, index, confirming, busy } = useCompanion();
  const update = useCompanion.setState;
  useEffect(() => disconnect, []);
  useEffect(() => selected ? play(selected, index) : undefined, [selected, index]);
  if (importing) return <Capture />;
  const fade = (opacity: number) => {
    selected?.binding.setRegionOpacity('left-hand', opacity);
    selected?.binding.setRegionOpacity('right-hand', opacity);
  };
  return <View style={layout.screen}>
    {selected ? <>
      {showBustGlow && <BustBackdrop />}
      <GaussianView camera={{ position: { x: 0, y: 0, z: .85 }, target: { x: 0, y: -.04, z: 0 }, verticalFovRadians: 1, nearM: .05, farM: 10 }}
        style={StyleSheet.absoluteFill} scene={selected.scene}
        accessibilityRole="image" accessibilityLabel={`Your persona, showing ${spoken(selected.steps[index]) ?? 'an expression'}`}
        onError={error => update({ message: explain(error, "This persona can't be shown right now. Go back and open it again.") })} />
      <View style={styles.footer}>
        <Text accessibilityLiveRegion="polite" style={type.body}>{message || spoken(selected.steps[index])}</Text>
        <Action title="Next expression" disabled={busy} onPress={() => update({ index: (index + 1) % selected.frames.length })} />
        <View style={layout.row}>
          <Action variant="secondary" title="Show hands" onPress={() => fade(1)} />
          <Action variant="secondary" title="Hide hands" onPress={() => fade(0)} />
        </View>
        <Action variant="secondary" title="Back to my personas" onPress={() => update({ selected: undefined, message: '' })} />
      </View>
    </> : <ScrollView contentContainerStyle={layout.scroll} keyboardShouldPersistTaps="handled">
      <Text accessibilityRole="header" style={type.title}>My personas</Text>
      {!ids && <TextInput placeholder="Receiver key" placeholderTextColor={color.placeholder} accessibilityLabel="Receiver key"
        secureTextEntry autoCapitalize="none" autoCorrect={false} value={token} style={layout.field}
        onChangeText={value => update({ token: value.trim() })} />}
      {ids && <Action title="Create from photos" disabled={busy} onPress={() => update({ importing: true })} />}
      <Action variant={ids ? 'secondary' : 'primary'} title={ids ? 'Refresh' : 'Connect'} busy={busy} onPress={() => void connect()} />
      <Text accessibilityLiveRegion="polite" style={type.body}>{message}</Text>
      {ids?.map((id, n) => {
        const name = `Persona ${n + 1}`;
        return <View key={id} style={styles.card} accessible={false}>
          <Text style={type.heading}>{name}</Text>
          <Text style={type.muted}>{id.slice(0, 8)}</Text>
          <View style={layout.row}>
            <Action title="Open" hint={`Opens ${name} in 3D`} disabled={busy} onPress={() => void connect(id)} />
            {confirming === id ? <>
              <Action variant="danger" title="Delete permanently" hint={`Deletes ${name} from the receiver`} disabled={busy} onPress={() => void connect(id, true)} />
              <Action variant="secondary" title="Keep" disabled={busy} onPress={() => update({ confirming: undefined })} />
            </> : <Action variant="secondary" title="Delete" hint={`Asks before deleting ${name}`} disabled={busy} onPress={() => update({ confirming: id })} />}
          </View>
        </View>;
      })}
      <Action variant="secondary" title="Disconnect" hint="Forgets your key on this device" onPress={disconnect} />
    </ScrollView>}
  </View>;
}

const styles = StyleSheet.create({
  footer: { position: 'absolute', bottom: 48, left: space.lg, right: space.lg, gap: space.sm },
  card: { backgroundColor: color.surface, borderRadius: 12, padding: space.md, gap: space.xs },
});
