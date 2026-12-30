import { useEffect } from 'react';
import { Image, ScrollView, Text, TextInput, View, Switch, StyleSheet } from 'react-native';
import Video from 'react-native-video';

import { Action, Capture, useFeed } from './Capture';
import { photos, slots } from './protocol';
import { refresh, build, connect, discard, exit, set, useSession } from './session';

export function Studio() {
  const { url, token, voice, phase, files, error, busy } = useSession();
  const recording = useFeed((s) => s.running);
  useEffect(() => () => exit(), []);
  return (
    <ScrollView style={s.screen} contentContainerStyle={s.panel} keyboardShouldPersistTaps="handled">
      <Text style={s.tag}>GAUSSIANEXPO / AVATAR STUDIO</Text>
      {error && (
        <Text accessibilityRole="alert" style={s.error}>
          {error}
        </Text>
      )}
      {busy ? (
        <Text accessibilityLiveRegion="polite" style={s.copy}>
          {busy}
        </Text>
      ) : (
        <>
          {phase === 'setup' && (
            <>
              <Text style={s.title}>Capture your likeness</Text>
              <Text style={s.copy}>8 photos · 1 guided minute</Text>
              <Text style={s.copy}>
                Use even light, clean the lens and disable filters. Keep the same hair, clothing and
                camera settings. Include your shoulders. Ask a helper for the back and crown.
              </Text>
              <Text style={s.copy}>
                Use matching 1080p or larger photos, ideally 12 MP. Video needs 1080p at 30 fps or
                better. Imported clips may include audio. Wear headphones for directional cues.
              </Text>
              <Text style={s.copy}>
                Pair with your private Studio server. Pairing fetches directions only. Images and video
                stay here until you choose to send them.
              </Text>
              <TextInput
                accessibilityLabel="Private Studio HTTPS origin"
                style={s.input}
                value={url}
                placeholder="https://studio.example.org"
                placeholderTextColor="#97a9b3"
                autoCapitalize="none"
                autoCorrect={false}
                onChangeText={(url) => set({ url })}
              />
              <TextInput
                accessibilityLabel="Studio token"
                style={s.input}
                secureTextEntry
                value={token}
                placeholder="Private pairing token"
                placeholderTextColor="#97a9b3"
                autoCapitalize="none"
                autoCorrect={false}
                onChangeText={(token) => set({ token })}
              />
              <View style={s.row}>
                <Text style={s.copy}>Spatial voice directions</Text>
                <Switch
                  accessibilityLabel="Spatial voice directions"
                  value={voice}
                  onValueChange={(voice) => set({ voice })}
                />
              </View>
              <Action title="Pair and begin" onPress={connect} />
            </>
          )}
          {phase === 'camera' && <Capture />}
          {phase === 'inspect' && (
            <>
              <Text style={s.title}>Review before sending</Text>
              <Text style={s.copy}>
                Check both ears, your hairline, and the back of your head. Replace any blurred or
                cropped view. Confirm the clip follows the timed guide.
              </Text>
            </>
          )}
          {phase === 'preview' && (
            <>
              <Text style={s.title}>Ready in GaussianExpo</Text>
              <Text style={s.copy}>
                Open Avatar Studio on your playback device. Use the same server and token to compare the
                moving avatar with these captures. After saving or rejecting there, refresh here.
              </Text>
              <Action title="Refresh review status" onPress={refresh} />
            </>
          )}
          {(phase === 'inspect' || phase === 'preview') && (
            <>
              <View style={s.grid}>
                {photos.map(([id], i) => (
                  <View key={id} style={{ width: '47%', gap: 6 }}>
                    <Image
                      accessibilityLabel={id}
                      source={{ uri: files[id] }}
                      style={{ aspectRatio: 0.8, borderRadius: 14 }}
                      resizeMode="contain"
                    />
                    {phase === 'inspect' ? (
                      <Action
                        title={'Replace ' + id}
                        onPress={() => set({ step: i, phase: 'camera' })}
                      />
                    ) : (
                      <Text style={s.copy}>{id}</Text>
                    )}
                  </View>
                ))}
              </View>
              <Video
                source={{ uri: files.video }}
                style={{ height: 280 }}
                controls
                paused
                resizeMode="contain"
              />
              {phase === 'inspect' && (
                <>
                  <Action
                    title="Replace video"
                    onPress={() => set({ step: slots.length - 1, phase: 'camera' })}
                  />
                  <Text style={s.copy}>
                    Send these 9 files to {url} for processing? Only use your own or authorized
                    captures. Review the avatar before saving it on that server.
                  </Text>
                  <Action title="Send and reconstruct" onPress={build} />
                </>
              )}
            </>
          )}
          {phase === 'saved' && <Text style={s.title}>Saved on your private server</Text>}
          {!recording && (
            <Action
              title={phase === 'saved' || phase === 'setup' ? 'Reset' : 'Discard session'}
              onPress={() => {
                if (phase === 'setup' || phase === 'saved') exit();
                else void discard();
              }}
            />
          )}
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
