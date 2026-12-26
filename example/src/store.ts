import { create } from 'zustand';
import { animatePersona, loadPersona, type Persona } from './persona';

interface ExampleState {
  persona?: Persona;
  isDrawn: boolean;
  error?: string;
  areHandsVisible: boolean;
  start: () => () => void;
  setDrawn: () => void;
  fail: (message: string) => void;
  toggleHands: () => void;
}

export const useExample = create<ExampleState>()((set, get) => ({
  isDrawn: false,
  areHandsVisible: true,

  start: () => {
    let isStopped = false;
    let stopAnimation: (() => void) | undefined;
    loadPersona()
      .then((persona) => {
        if (isStopped) return;
        set({ persona });
        stopAnimation = animatePersona(persona);
      })
      .catch((error: unknown) => get().fail(error instanceof Error ? error.message : String(error)));
    return () => {
      isStopped = true;
      stopAnimation?.();
    };
  },

  setDrawn: () => set({ isDrawn: true }),
  fail: (error) => {
    console.error(error);
    set({ error });
  },

  toggleHands: () => {
    const { persona, areHandsVisible } = get();
    const opacity = areHandsVisible ? 0 : 1;
    persona?.scene.setRegionOpacity('left-hand', opacity);
    persona?.scene.setRegionOpacity('right-hand', opacity);
    set({ areHandsVisible: !areHandsVisible });
  },
}));
