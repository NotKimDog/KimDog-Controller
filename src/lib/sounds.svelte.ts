// The app's sounds, made here rather than played from files. Each kind has its own switch and volume.
export type Kind = "connections" | "notifications" | "alerts";
type Choice = { on: boolean; volume: number };
type Sounds = { volume: number } & Record<Kind, Choice>;

const KEY = "sounds";

function load(): Sounds {
  const start: Sounds = {
    volume: 80,
    // Connection sounds were their own switch before, and started off.
    connections: { on: localStorage.getItem("connectionSounds") === "on", volume: 70 },
    notifications: { on: true, volume: 70 },
    alerts: { on: true, volume: 90 },
  };
  try {
    return { ...start, ...JSON.parse(localStorage.getItem(KEY) ?? "{}") };
  } catch {
    return start;
  }
}

export const sounds = $state(load());
const save = () => localStorage.setItem(KEY, JSON.stringify(sounds));

export function setMasterVolume(volume: number) {
  sounds.volume = volume;
  save();
}
export function setSound(kind: Kind, change: Partial<Choice>) {
  Object.assign(sounds[kind], change);
  save();
}

/** One voice: where its pitch starts and slides to, when it starts and how long it rings, in seconds. */
type Note = { from: number; to?: number; at: number; length: number; wave?: OscillatorType; level?: number };

/** A struck bell: a clear note with quieter, shorter overtones above it. */
const bell = (pitch: number, at: number): Note[] => [
  { from: pitch, at, length: 0.9 },
  { from: pitch * 2.76, at, length: 0.35, level: 0.35 },
  { from: pitch * 5.4, at, length: 0.12, level: 0.18 },
];
/** A short electronic pip. */
const pip = (pitch: number, at: number): Note => ({ from: pitch, at, length: 0.11, wave: "square", level: 0.45 });

// Each is a different kind of sound, so it is known without looking.
const TUNES: Record<string, Note[]> = {
  // A soft pop that slides up, then a click as it seats.
  connected: [{ from: 220, to: 660, at: 0, length: 0.16, wave: "triangle" }, { from: 1320, at: 0.17, length: 0.08, level: 0.6 }],
  // The same slide going down, lower and longer.
  disconnected: [{ from: 520, to: 130, at: 0, length: 0.38, wave: "triangle" }],
  // Two chimes of a bell.
  notification: [...bell(1175, 0), ...bell(880, 0.16)],
  // Three urgent pips, twice.
  alert: [0, 0.14, 0.28, 0.62, 0.76, 0.9].map((at) => pip(988, at)),
};

let audio: AudioContext | null = null;

function play(kind: Kind, tune: keyof typeof TUNES) {
  const master = (sounds.volume / 100) * (sounds[kind].volume / 100);
  if (master <= 0) return;
  audio ??= new AudioContext();
  void audio.resume();
  for (const { from, to, at: offset, length, wave = "sine", level = 1 } of TUNES[tune]) {
    const note = audio.createOscillator(), gain = audio.createGain();
    const at = audio.currentTime + 0.01 + offset;
    note.type = wave;
    note.frequency.setValueAtTime(from, at);
    if (to) note.frequency.exponentialRampToValueAtTime(to, at + length);
    gain.gain.setValueAtTime(0.0001, at);
    gain.gain.exponentialRampToValueAtTime(0.25 * master * level, at + 0.01);
    gain.gain.exponentialRampToValueAtTime(0.0001, at + length);
    note.connect(gain).connect(audio.destination);
    note.start(at);
    note.stop(at + length + 0.02);
  }
}

export function connectionTone(connected: boolean) {
  if (sounds.connections.on) play("connections", connected ? "connected" : "disconnected");
}
export function notificationTone() {
  if (sounds.notifications.on) play("notifications", "notification");
}
export function alertTone() {
  if (sounds.alerts.on) play("alerts", "alert");
}
/** Plays a kind's sound so its volume can be judged, whether or not it is switched on. */
export function preview(kind: Kind) {
  play(kind, kind === "connections" ? "connected" : kind === "alerts" ? "alert" : "notification");
}
