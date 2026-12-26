// The rail's sections, and the pages found inside each one.
export type Section = { id: string; label: string; pages: string[]; style?: "column" | "tabs" };

export const SECTIONS: Section[] = [
  { id: "overview", label: "Home", pages: ["overview"] },
  { id: "devices", label: "Devices", style: "column", pages: ["devices", "wheelbase", "steering-wheel", "pedals", "shifter", "handbrake", "stalks"] },
  { id: "games", label: "Games", style: "tabs", pages: ["games", "game-telemetry", "telemetry-guide"] },
  { id: "led-studio", label: "Lighting", style: "tabs", pages: ["led-studio", "ambient"] },
  { id: "profiles", label: "Controls", style: "tabs", pages: ["mapping", "share", "profiles"] },
  { id: "debug", label: "Debug", pages: ["debug"] },
  { id: "settings", label: "Settings", pages: ["settings"] },
];

export const sectionOf = (page: string) => SECTIONS.find((section) => section.pages.includes(page));
