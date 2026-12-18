import { useCallback, useState } from "react";

const TOKENS = {
  first: "line-first",
  second: "line-second",
  data: "line-data",
  tied: "line-tied",
  lost: "lost",
  invented: "invented",
  fine: "fine",
  text: "foreground",
  muted: "muted-foreground",
  grid: "grid",
  field: "input",
  background: "background",
  control: "primary",
  controlText: "primary-foreground",
} as const;

export type Palette = Record<keyof typeof TOKENS, string>;

const STORAGE_KEY = "nonfic-playground-dark";

function initiallyDark(): boolean {
  const linked = new URLSearchParams(location.search).get("theme");
  if (linked === "dark" || linked === "light") {
    return linked === "dark";
  }
  try {
    const stored = localStorage.getItem(STORAGE_KEY);
    if (stored !== null) {
      return stored === "true";
    }
  } catch {
    // Storage can be blocked; fall back to the system setting.
  }
  return matchMedia("(prefers-color-scheme: dark)").matches;
}

function applyTheme(dark: boolean): Palette {
  document.documentElement.classList.toggle("dark", dark);
  const style = getComputedStyle(document.documentElement);
  return Object.fromEntries(
    Object.entries(TOKENS).map(([name, token]) => [name, style.getPropertyValue(`--${token}`).trim()]),
  ) as Palette;
}

export function useTheme(): { dark: boolean; palette: Palette; setDark: (dark: boolean) => void } {
  const [theme, setTheme] = useState(() => {
    const dark = initiallyDark();
    return { dark, palette: applyTheme(dark) };
  });
  const setDark = useCallback((dark: boolean) => {
    setTheme({ dark, palette: applyTheme(dark) });
    try {
      localStorage.setItem(STORAGE_KEY, String(dark));
    } catch {
      // Storage can be blocked; the theme still applies for this visit.
    }
  }, []);
  return { ...theme, setDark };
}
