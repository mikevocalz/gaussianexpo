import { Asset } from 'expo-asset';
import { File } from 'expo-file-system';
import { GaussianScene, GnmRig, type RigBinding } from 'gaussianexpo';
import { createSynchronizable, isBundleModeEnabled, scheduleOnRN, scheduleOnUI, type Synchronizable } from 'react-native-worklets';
import mannequin from '../assets/mannequin.splat';
import personaRig from '../assets/persona.gnmpack';
import { orDispose } from './orDispose';

export interface Persona {
  scene: GaussianScene;
  rig: GnmRig;
  binding: RigBinding;
}

async function readAsset(module: number): Promise<ArrayBuffer> {
  const asset = await Asset.fromModule(module).downloadAsync();
  if (!asset.localUri) throw new Error(`${asset.name} has no local file`);
  return new File(asset.localUri).arrayBuffer();
}

/** Loads the mannequin and attaches it to the GNM rig it was sampled from. */
export async function loadPersona(): Promise<Persona> {
  const [splats, pack] = await Promise.all([readAsset(mannequin), readAsset(personaRig)]);
  const scene = await GaussianScene.load(splats, { format: 'splat', upAxis: 'y-up' });
  const rig = await orDispose([scene], () => GnmRig.load(pack));
  const binding = await orDispose([scene, rig], () => scene.bindToRig(rig));
  return { scene, rig, binding };
}

/** Axis-angle triplets, in radians, that raise the hands in front of the shoulders. */
export const RAISED_HANDS: Record<string, [number, number, number]> = {
  left_arm: [0.7, 0, 0.3],
  right_arm: [0.7, 0, 0.3],
  left_elbow: [0, 2.15, 0],
  right_elbow: [0, 2.15, 0],
};

/** First two components of GNM's lower-face expression region. */
const LOWER_FACE = [200, 201] as const;

/** Moves the head, hands and mouth on the UI thread until the returned function is called. */
/**
 * Animates the persona on the UI thread until the returned function is called. `onStopped` runs on
 * the JS thread after the last frame, when the rig is safe to dispose.
 */
export function animatePersona({ rig }: Persona, onStopped: () => void): () => void {
  if (!isBundleModeEnabled()) throw new Error('Bundle Mode is off. Restart Metro with --clear.');
  const isRunning = createSynchronizable(true);
  scheduleOnUI(animate, rig, isRunning, onStopped);
  return () => isRunning.setBlocking(false);
}

/**
 * Runs once per frame on the UI runtime, so the persona keeps moving while JavaScript is busy. The
 * rig is the same native object there, and only the two parameter buffers are created.
 */
function animate(rig: GnmRig, isRunning: Synchronizable<boolean>, onStopped: () => void) {
  'worklet';
  const joints = new Map(rig.jointNames.map((name, index) => [name, index * 3]));
  const rotations = new Float32Array(joints.size * 3);
  const expression = new Float32Array(rig.expressionCount);

  const rotate = (joint: string, x: number, y: number, z: number) => {
    const offset = joints.get(joint);
    if (offset !== undefined) rotations.set([x, y, z], offset);
  };
  for (const [joint, angles] of Object.entries(RAISED_HANDS)) rotate(joint, ...angles);
  const fingers = [...joints.keys()].filter((name) => /_hand_(index|middle|ring|pinky)_[1-3]$/.test(name));

  requestAnimationFrame(function draw(time) {
    if (!isRunning.getBlocking()) return scheduleOnRN(onStopped);
    const seconds = time / 1000;
    rotate('head', 0.08 * Math.sin(seconds * 0.7), 0, 0.3 * Math.sin(seconds * 0.5));
    rotate('neck', 0, 0, 0.12 * Math.sin(seconds * 0.5));
    const curl = -0.2 - 0.15 * Math.sin(seconds * 1.3);
    for (const finger of fingers) rotate(finger, curl, 0, 0);
    expression[LOWER_FACE[0]] = 1.5 * Math.sin(seconds * 2.1);
    expression[LOWER_FACE[1]] = 1.5 * Math.sin(seconds * 1.7);

    rig.commitFrame({ expression: expression.buffer, rotations: rotations.buffer });
    requestAnimationFrame(draw);
  });
}
