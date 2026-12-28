// Light, dark or true black, and the accent colour. The choice is part of the
// app's preferences; a copy is kept here so the first frame is already right.
export type Theme = "dark" | "light" | "oled" | "system";

export type CustomTheme = {
  id: string; name: string; author: string; background: string; sidebar: string; cards: string;
  text: string; muted: string; accent: string; radius: number;
};
export type Weight = "normal" | "bold" | "black";
export type Font = "geist" | "mono" | "system";
export const FONTS: [Font, string, string][] = [
  ["geist", "Geist", "The KimDog Studios website's font"],
  ["mono", "Geist Mono", "Every letter the same width"],
  ["system", "Windows Default", "Your PC's own fonts"],
];

export const WEIGHTS: [Weight, string][] = [["normal", "Normal"], ["bold", "Bold"], ["black", "Extra Bold"]];
export const DEFAULT_ACCENT = "#9d6bff";
export const THEMES: [Theme, string, string][] = [
  ["dark", "Dark", "The usual KimDog Controller look"],
  ["light", "Light", "Bright, for a lit room"],
  ["oled", "OLED Black", "True black for OLED screens"],
  ["system", "Match Windows", "Follows your system setting"],
];
export const ACCENTS: [string, string][] = [
  [DEFAULT_ACCENT, "Purple"], ["#8c00ff", "KimDog Studios Purple"], ["#3b82f6", "Blue"], ["#06b6d4", "Cyan"], ["#22c55e", "Green"],
  ["#f97316", "Orange"], ["#ef4444", "Red"], ["#ec4899", "Pink"],
];

const KEY = "appearance";
const THEME_KEY = "customThemes";
let custom: CustomTheme[] = JSON.parse(localStorage.getItem(THEME_KEY) ?? "[]");
let trying: CustomTheme | null = null;

/** Brightness of a colour as the eye sees it, 0 to 1. */
function light_of(hex: string) {
  const [r, g, b] = [1, 3, 5].map((at) => {
    const part = parseInt(hex.slice(at, at + 2), 16) / 255;
    return part <= 0.03928 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4;
  });
  return r * 0.2126 + g * 0.7152 + b * 0.0722;
}

/** How far apart two colours are to read, from 1 (the same) to 21. */
export function contrast(a: string, b: string) {
  const [high, low] = [light_of(a), light_of(b)].sort((x, y) => y - x);
  return (high + 0.05) / (low + 0.05);
}

/** Everything a made theme sets, from its few choices. */
function colours(theme: CustomTheme, bright: boolean): [string, string][] {
  const toward = (share: number) => `color-mix(in srgb, ${theme.cards}, ${theme.text} ${share}%)`;
  return [
    ["--kmd-canvas", theme.background], ["--kmd-navigation", theme.sidebar], ["--kmd-surface", theme.cards],
    ["--kmd-raised", toward(6)], ["--kmd-hover", toward(13)], ["--panel", theme.cards],
    ["--kmd-text", theme.text], ["--kmd-muted", theme.muted], ["--kmd-ink", theme.text],
    ["--kmd-sink", bright ? "#7a82a0" : "#000000"],
    ["--kmd-stroke", `color-mix(in srgb, ${theme.text} 13%, transparent)`],
    ["--kmd-stroke-hover", `color-mix(in srgb, ${theme.text} 28%, transparent)`],
    ["--radius", `${theme.radius}px`], ["--radius-sm", `${Math.round(theme.radius * 0.6)}px`],
    ["--radius-lg", `${Math.round(theme.radius * 1.3)}px`],
  ];
}
const MADE = ["--kmd-canvas", "--kmd-navigation", "--kmd-surface", "--kmd-raised", "--kmd-hover", "--panel",
  "--kmd-text", "--kmd-muted", "--kmd-ink", "--kmd-sink", "--kmd-stroke", "--kmd-stroke-hover", "--radius",
  "--radius-sm", "--radius-lg"];
const light = window.matchMedia("(prefers-color-scheme: light)");
let chosen: { theme: string; accent: string; weight: Weight; font: Font } = { theme: "dark", accent: DEFAULT_ACCENT, weight: "normal", font: "geist" };

/** Dark or white writing on the accent, whichever reads better. */
function inkOn(hex: string) {
  const [r, g, b] = [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));
  return r * 0.299 + g * 0.587 + b * 0.114 > 160 ? "#10121c" : "#ffffff";
}

function paint() {
  const root = document.documentElement;
  const { theme, weight, font } = chosen;
  const made = trying ?? custom.find((item) => theme === `custom:${item.id}`);
  const accent = made?.accent ?? chosen.accent;
  root.dataset.weight = weight;
  root.dataset.font = font;
  for (const name of MADE) root.style.removeProperty(name);
  // A made theme colours the whole app itself.
  if (made) root.dataset.made = "yes";
  else delete root.dataset.made;
  if (made) {
    const bright = light_of(made.background) > 0.4;
    root.dataset.theme = bright ? "light" : "dark";
    for (const [name, value] of colours(made, bright)) root.style.setProperty(name, value);
  } else {
    root.dataset.theme = theme === "system" ? (light.matches ? "light" : "dark") : theme.startsWith("custom:") ? "dark" : theme;
  }
  const own: [string, string][] = [
    ["--kmd-accent", accent],
    ["--kmd-accent-1", accent],
    ["--kmd-accent-2", accent],
    ["--kmd-accent-3", `color-mix(in srgb, ${accent} 68%, #000)`],
    ["--kmd-accent-hover", `color-mix(in srgb, ${accent} 78%, #fff)`],
    ["--kmd-glow", accent],
    ["--kmd-accent-ink", inkOn(accent)],
  ];
  // The default purple is left to the stylesheet.
  for (const [name, value] of own) {
    if (accent.toLowerCase() === DEFAULT_ACCENT) root.style.removeProperty(name);
    else root.style.setProperty(name, value);
  }
}

export function applyAppearance(theme: string | undefined, accent: string | undefined, weight: string | undefined, font: string | undefined) {
  chosen = {
    theme: theme && (THEMES.some(([id]) => id === theme) || theme.startsWith("custom:")) ? theme : "dark",
    accent: /^#[0-9a-f]{6}$/i.test(accent ?? "") ? accent! : DEFAULT_ACCENT,
    weight: WEIGHTS.some(([id]) => id === weight) ? (weight as Weight) : "normal",
    font: FONTS.some(([id]) => id === font) ? (font as Font) : "geist",
  };
  localStorage.setItem(KEY, JSON.stringify(chosen));
  paint();
}

/** The themes that have been made, so one of them can be shown. */
export function setThemes(themes: CustomTheme[]) {
  custom = themes;
  localStorage.setItem(THEME_KEY, JSON.stringify(themes));
  paint();
}

/** Shows a theme still being made, or with null goes back to the chosen one. */
export function previewTheme(theme: CustomTheme | null) {
  trying = theme;
  paint();
}

/** Called before the first frame, with what was last used. */
export function startAppearance() {
  try { chosen = { ...chosen, ...JSON.parse(localStorage.getItem(KEY) ?? "{}") }; }
  catch { /* The default look. */ }
  paint();
  light.addEventListener("change", paint);
}
