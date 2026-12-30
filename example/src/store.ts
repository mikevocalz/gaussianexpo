import { create } from 'zustand';
import { release } from './orDispose';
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
        if (isStopped) return release(persona);
        set({ persona });
        stopAnimation = animatePersona(persona, () => release(persona));
      })
      .catch((error: unknown) => get().fail(error instanceof Error ? error.message : String(error)));
    return () => {
      isStopped = true;
      const { persona } = get();
      set({ persona: undefined, isDrawn: false });
      if (stopAnimation) stopAnimation();
      else release(persona);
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
    persona?.binding.setRegionOpacity('left-hand', opacity);
    persona?.binding.setRegionOpacity('right-hand', opacity);
    set({ areHandsVisible: !areHandsVisible });
  },
}));
