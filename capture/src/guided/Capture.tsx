import { File, Paths } from 'expo-file-system';
import { useEffect, useRef } from 'react';
import { AppState, Image, Pressable, Text, View, StyleSheet } from 'react-native';
import {
  Camera,
  useCameraPermission,
  usePhotoOutput,
  useVideoOutput,
  type Recorder,
} from 'react-native-vision-camera';
import { launchImageLibrary } from 'react-native-image-picker';
import { create } from 'zustand';
import { choose, useSession, set } from './session';
import { cueAt, cues, photos, slots } from './protocol';

const useFeed = create(() => ({ ready: false, running: false, elapsed: 0, back: false }));
const feed = useFeed.setState;
const uri = (s: string) => (s.startsWith('file:') ? s : 'file://' + s);
export function Action({
  title,
  onPress,
  disabled = false,
}: {
  title: string;
  onPress: () => void;
  disabled?: boolean;
}) {
  return (
    <Pressable
      accessibilityRole="button"
      disabled={disabled}
      onPress={onPress}
      style={({ pressed }) => ({
        backgroundColor: '#223a43',
        opacity: disabled ? 0.4 : pressed ? 0.7 : 1,
        borderRadius: 16,
        padding: 15,
        minHeight: 48,
      })}
    >
      <Text style={{ fontWeight: '600', color: '#ceffeb', textAlign: 'center' }}>{title}</Text>
    </Pressable>
  );
}
export function Capture() {
  const { step, guide, failures, files } = useSession();
  const { ready, running, elapsed, back } = useFeed();
  const video = step === photos.length;
  const id = slots[step]!;
  const { hasPermission, requestPermission } = useCameraPermission();
  const photo = usePhotoOutput({ containerFormat: 'jpeg' });
  const movie = useVideoOutput({ enableAudio: false });
  const rec = useRef<Recorder | null>(null);
  const generation = useRef(0);
  const timer = useRef<ReturnType<typeof setInterval> | undefined>(undefined);
  function stop() {
    generation.current++;
    clearInterval(timer.current);
    guide?.stop();
    const r = rec.current;
    rec.current = null;
    if (r) void r.cancelRecording().catch(() => {});
    feed({ running: false, elapsed: 0 });
  }
  useEffect(() => {
    feed({ ready: false });
    const sub = AppState.addEventListener('change', (s) => {
      if (s !== 'active') stop();
    });
    return () => {
      sub.remove();
      stop();
    };
  }, [step, back]);
  useEffect(() => {
    if (ready && !video && !running) {
      guide?.stop();
      guide?.play(step);
    }
  }, [ready, step]);
  function fail(e: Error) {
    stop();
    set({ error: e.message });
  }
  async function capture() {
    const g = ++generation.current;
    feed({ running: true, elapsed: 0 });
    set({ error: '' });
    const complete = (path: string) => {
      if (g !== generation.current) return;
      rec.current = null;
      stop();
      choose(uri(path), true);
    };
    try {
      if (!video) {
        await new Promise((r) => setTimeout(r, 3000));
        if (g === generation.current) complete((await photo.capturePhotoToFile({}, {})).filePath);
        return;
      }
      const r = await movie.createRecorder({ maxDuration: 61 });
      if (g !== generation.current) return;
      rec.current = r;
      await r.startRecording(complete, (e) => {
        if (g === generation.current) fail(e);
      });
      if (g !== generation.current) return;
      guide?.video();
      const start = Date.now();
      timer.current = setInterval(() => feed({ elapsed: Date.now() - start }), 200);
    } catch (e) {
      if (g === generation.current) fail(e as Error);
    }
  }
  async function pick() {
    try {
      const result = await launchImageLibrary({
        mediaType: video ? 'video' : 'photo',
        selectionLimit: 1,
      });
      if (result.didCancel) return;
      const path = result.assets?.[0]?.uri;
      if (!path) throw Error('Choose a local file.');
      if (path.startsWith('content://')) {
        const copy = new File(Paths.cache, 'take-' + Date.now() + (video ? '.mp4' : '.jpg'));
        new File(path).copy(copy);
        choose(copy.uri, true);
      } else choose(path);
    } catch (e) {
      set({ error: String(e) });
    }
  }
  const line = video
    ? running
      ? cues[cueAt(elapsed)]![1]
      : 'Follow the one-minute guide. The camera records silent video.'
    : photos[step]![1];
  return (
    <>
      <Text style={{ color: '#8ce6bf' }}>
        STEP {step + 1} / 9 {id.toUpperCase()}
      </Text>
      <Text
        accessibilityLiveRegion="polite"
        style={{ fontSize: 23, fontWeight: '600', color: 'white' }}
      >
        {line}
      </Text>
      {failures[id] && <Text style={{ color: '#ffa986' }}>{failures[id]}</Text>}
      {hasPermission ? (
        <View style={{ height: 322, borderRadius: 22, overflow: 'hidden', backgroundColor: '#191d26' }}>
          <Camera
            key={id + back}
            style={StyleSheet.absoluteFill}
            device={back ? 'back' : 'front'}
            outputs={video ? [movie] : [photo]}
            mirrorMode="off"
            isActive
            constraints={[{ fps: 30 }]}
            onStarted={() => feed({ ready: true })}
            onError={fail}
            onInterruptionStarted={stop}
          />
          <View
            pointerEvents="none"
            style={{
              alignSelf: 'center',
              marginTop: 22,
              width: 198,
              height: 250,
              borderRadius: 120,
              borderColor: '#b9fadb99',
              borderWidth: 2,
            }}
          />
          <Text style={{ color: 'white', alignSelf: 'center', backgroundColor: '#111b', padding: 6 }}>
            {running
              ? video
                ? Math.max(0, 60 - Math.floor(elapsed / 1000)) + ' seconds left'
                : 'Hold still…'
              : 'Keep hair and chin inside the outline'}
          </Text>
        </View>
      ) : (
        <Action title="Allow camera access" onPress={() => void requestPermission()} />
      )}
      {running ? (
        <Action title="Cancel take" onPress={stop} />
      ) : (
        <>
          {hasPermission && (
            <Action
              title={video ? 'Start guided video' : 'Take photo in 3 seconds'}
              disabled={!ready}
              onPress={capture}
            />
          )}
          <Action title={video ? 'Import timed video' : 'Choose photo'} onPress={pick} />
          {hasPermission && <Action title="Switch camera" onPress={() => feed({ back: !back })} />}
          {video &&
            cues.map(([time, line]) => (
              <Text key={time} style={{ color: '#d9e5e3' }}>
                {time}s {line}
              </Text>
            ))}
          {files[id] && !video && (
            <Image source={{ uri: files[id] }} style={{ height: 90, width: 90 }} />
          )}
        </>
      )}
    </>
  );
}
export { useFeed };
