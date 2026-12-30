import { BustBackdrop } from './BustBackdrop';
import { Capture } from './capture/Capture';
import { useEffect } from 'react';
import { GaussianView } from 'gaussianexpo';
import { Pressable, ScrollView, StyleSheet, Text, TextInput, View } from 'react-native';
import { connect, disconnect, play, useCompanion } from './companionStore';

function Action({ label, run }: { label: string; run: () => void }) {
  const busy = useCompanion(s => s.busy);
  return <Pressable accessibilityRole="button" disabled={busy} onPress={run} style={styles.action}>
    <Text style={styles.label}>{label}</Text>
  </Pressable>;
}

export function Companion({ showBustGlow = false }: { showBustGlow?: boolean }) {
  const { importing, token, ids, message, selected, index, confirming } = useCompanion();
  const update = useCompanion.setState;
  useEffect(() => disconnect, []);
  useEffect(() => selected ? play(selected, index) : undefined, [selected, index]);
  if (importing) return <Capture />;
  return <View style={styles.screen}>
    {selected ? <>
      {showBustGlow && <BustBackdrop />}
      <GaussianView camera={{ position:{x:0,y:0,z:.85},target:{x:0,y:-.04,z:0},verticalFovRadians:1,nearM:.05,farM:10 }} style={StyleSheet.absoluteFill} scene={selected.scene}
        accessibilityRole="image" accessibilityLabel={`Persona showing ${selected.steps[index]?.replace(/_/g, ' ') ?? 'an expression'}`}
        onError={error => update({ message: error.message })} />
      <View style={styles.footer}>
        <Text style={styles.text}>{message || selected.steps[index]?.replace(/_/g, ' ')}</Text>
        <Action label="Next expression" run={() => update({ index: (index + 1) % selected.frames.length })} />
        <Action label="Show template hands" run={() => { selected.binding.setRegionOpacity("left-hand", 1); selected.binding.setRegionOpacity("right-hand", 1); }} />
        <Action label="Hide hands" run={() => { selected.binding.setRegionOpacity("left-hand", 0); selected.binding.setRegionOpacity("right-hand", 0); }} />
        <Action label="My Personas" run={() => update({ selected: undefined, message: '' })} />
      </View>
    </> : <ScrollView contentContainerStyle={styles.list} keyboardShouldPersistTaps="handled">
      <Text style={styles.title}>My Personas</Text>
      {!ids && <TextInput placeholder="Receiver key" accessibilityLabel="Receiver key" secureTextEntry
        autoCapitalize="none" autoCorrect={false} value={token} style={styles.input}
        onChangeText={value => update({ token: value.trim() })} />}
      {ids && <Action label="Create from photos" run={() => update({ importing: true })} />}
      <Action label={ids ? 'Refresh' : 'Connect'} run={() => void connect()} />
      <Text accessibilityLiveRegion="polite" style={styles.text}>{message}</Text>
      {ids?.map(id => <View key={id} style={styles.row}>
        <Action label={'View ' + id.slice(0, 8)} run={() => void connect(id)} />
        {confirming === id ? <>
          <Action label="Delete permanently" run={() => void connect(id, true)} />
          <Action label="Cancel" run={() => update({ confirming: undefined })} />
        </> : <Action label="Delete" run={() => update({ confirming: id })} />}
      </View>)}
      <Pressable accessibilityRole="button" onPress={disconnect} style={styles.action}>
        <Text style={styles.label}>Disconnect</Text>
      </Pressable>
    </ScrollView>}
  </View>;
}

const styles = StyleSheet.create({
  screen: { flex: 1, backgroundColor: '#101014' },
  list: { paddingHorizontal: 24, paddingVertical: 72, gap: 14 },
  title: { color: 'white', fontWeight: '600', fontSize: 28 },
  text: { color: 'white', fontSize: 16 },
  row: { flexDirection: 'row', flexWrap: 'wrap', gap: 8 },
  input: { backgroundColor: '#eeeef3', color: '#101014', padding: 16, borderRadius: 12 },
  action: { backgroundColor: '#deebff', padding: 14, borderRadius: 12, minHeight: 46 },
  label: { color: '#102137', fontWeight: '600' },
  footer: { position: 'absolute', bottom: 48, left: 24, right: 24, gap: 10 },
});
