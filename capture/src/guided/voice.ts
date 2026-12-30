import {
  AudioContext,
  type AudioBuffer,
  type AudioBufferSourceNode,
  type PannerNode,
} from 'react-native-audio-api';
import { cues, photos } from './protocol';

// Head-relative coordinates in metres. One mono voice per position, no dry path.
export class Guide {
  private context = new AudioContext();
  private buffers: AudioBuffer[] = [];
  private live: [AudioBufferSourceNode, PannerNode][] = [];
  async prepare(get: (path: string) => Promise<Response>) {
    await this.context.resume();
    for (let i = 0; i < photos.length + cues.length; i++) {
      const wav = await (await get('/cue/' + i)).arrayBuffer();
      this.buffers.push(await this.context.decodeAudioData(wav));
    }
  }
  play(index: number, seconds = 0) {
    const direction = (index < photos.length ? photos[index] : cues[index - photos.length])![2];
    const source = this.context.createBufferSource();
    source.buffer = this.buffers[index]!;
    const pan = this.context.createPanner({
      panningModel: 'equalpower',
      distanceModel: 'inverse',
      refDistance: 1,
      rolloffFactor: 0,
      positionX: direction * 0.85,
      positionY: 0,
      positionZ: -0.75,
    });
    source.connect(pan);
    pan.connect(this.context.destination);
    this.live.push([source, pan]);
    source.start(this.context.currentTime + seconds);
  }
  video() {
    this.stop();
    cues.forEach(([time], i) => this.play(photos.length + i, time));
  }
  stop() {
    for (const [source, pan] of this.live.splice(0)) {
      try {
        source.stop();
      } catch {
        /* already ended */
      }
      source.disconnect();
      pan.disconnect();
    }
  }
  close() {
    this.stop();
    void this.context.close();
  }
}
