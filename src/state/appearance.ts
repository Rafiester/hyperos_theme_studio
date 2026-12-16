import { create } from 'zustand';

export type Appearance = 'dark' | 'light' | 'system';
const APPEARANCE_KEY = 'mts.appearance.v1';

function loadAppearance(): Appearance {
  try {
    const saved = localStorage.getItem(APPEARANCE_KEY);
    if (saved === 'light' || saved === 'system') return saved;
  } catch {
    // The default also applies when local preferences are unavailable.
  }
  return 'dark';
}

const initial = loadAppearance();
document.documentElement.dataset.appearance = initial;
export const useAppearance = create<{ appearance: Appearance }>(() => ({ appearance: initial }));

export function setAppearance(appearance: Appearance) {
  document.documentElement.dataset.appearance = appearance;
  useAppearance.setState({ appearance });
  try {
    localStorage.setItem(APPEARANCE_KEY, appearance);
  } catch {
    // The current session can still use the selected appearance.
  }
}
