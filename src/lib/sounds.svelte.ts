// The app's sounds, made here rather than played from files. Each kind has its own switch, volume and
// choice of sound.
export type Kind = "connections" | "notifications" | "alerts";
/** `tune` counts from 0, which is Sound 1. */
type Choice = { on: boolean; volume: number; tune: number };
type Sounds = { volume: number } & Record<Kind, Choice>;

const KEY = "sounds";

function load(): Sounds {
  const start: Sounds = {
    volume: 80,
    // Connection sounds were their own switch before, and started off.
    connections: { on: localStorage.getItem("connectionSounds") === "on", volume: 70, tune: 0 },
    notifications: { on: true, volume: 70, tune: 0 },
    alerts: { on: true, volume: 90, tune: 0 },
  };
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    // Kind by kind, so a choice saved before there were tunes keeps Sound 1.
    return {
      volume: saved.volume ?? start.volume,
      connections: { ...start.connections, ...saved.connections },
      notifications: { ...start.notifications, ...saved.notifications },
      alerts: { ...start.alerts, ...saved.alerts },
    };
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

const tone = (from: number, at: number, length: number, rest: Partial<Note> = {}): Note => ({ from, at, length, ...rest });
/** Notes one after another, evenly spaced. */
const run = (pitches: number[], gap: number, length: number, rest: Partial<Note> = {}) =>
  pitches.map((pitch, index) => tone(pitch, index * gap, length, rest));

type Tune = { name: string; notes: Note[] };
/** A device sound is a pair, so plugging in and dropping out belong together. */
type Pair = Tune & { gone: Note[] };

const CONNECTIONS: Pair[] = [
  {
    name: "Pop and slide",
    notes: [tone(220, 0, 0.16, { to: 660, wave: "triangle" }), tone(1320, 0.17, 0.08, { level: 0.6 })],
    gone: [tone(520, 0, 0.38, { to: 130, wave: "triangle" })],
  },
  { name: "Two notes", notes: run([659, 988], 0.13, 0.3), gone: run([988, 659], 0.13, 0.3) },
  {
    name: "Clicks",
    notes: run([1500, 2100], 0.09, 0.04, { wave: "square", level: 0.4 }),
    gone: [tone(600, 0, 0.07, { wave: "square", level: 0.4 })],
  },
  {
    name: "Power up",
    notes: [tone(110, 0, 0.5, { to: 880, wave: "sawtooth", level: 0.35 })],
    gone: [tone(880, 0, 0.6, { to: 70, wave: "sawtooth", level: 0.35 })],
  },
  { name: "Arpeggio", notes: run([523, 659, 784, 1047], 0.07, 0.22), gone: run([1047, 784, 659, 523], 0.07, 0.22) },
];

const NOTIFICATIONS: Tune[] = [
  { name: "Bell chimes", notes: [...bell(1175, 0), ...bell(880, 0.16)] },
  { name: "Single ding", notes: bell(1568, 0) },
  { name: "Marimba", notes: run([784, 988, 1319], 0.09, 0.2, { wave: "triangle" }) },
  { name: "Bubbles", notes: [tone(300, 0, 0.09, { to: 900 }), tone(450, 0.13, 0.09, { to: 1350 })] },
  { name: "Soft chord", notes: [523, 659, 784].map((pitch) => tone(pitch, 0, 0.8, { level: 0.55 })) },
];

const ALERTS: Tune[] = [
  { name: "Urgent pips", notes: [0, 0.14, 0.28, 0.62, 0.76, 0.9].map((at) => pip(988, at)) },
  { name: "Siren", notes: run([960, 720, 960, 720, 960, 720], 0.22, 0.22, { wave: "square", level: 0.4 }) },
  { name: "Klaxon", notes: run([233, 233], 0.5, 0.42, { wave: "sawtooth", level: 0.6 }) },
  { name: "Rising warning", notes: [0, 0.3, 0.6].map((at) => tone(440, at, 0.24, { to: 1320, wave: "triangle" })) },
  { name: "Low beeps", notes: run([440, 440, 440], 0.3, 0.2, { wave: "square", level: 0.5 }) },
];

const TUNES: Record<Kind, Tune[]> = { connections: CONNECTIONS, notifications: NOTIFICATIONS, alerts: ALERTS };
/** What can be picked for a kind, in the order of Sound 1, Sound 2 and so on. */
export const tunesFor = (kind: Kind) => TUNES[kind].map((tune) => tune.name);

let audio: AudioContext | null = null;

function play(kind: Kind, notes: Note[], delay = 0) {
  const master = (sounds.volume / 100) * (sounds[kind].volume / 100);
  if (master <= 0) return;
  audio ??= new AudioContext();
  void audio.resume();
  for (const { from, to, at: offset, length, wave = "sine", level = 1 } of notes) {
    const note = audio.createOscillator(), gain = audio.createGain();
    const at = audio.currentTime + 0.01 + delay + offset;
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

/** The chosen tune, or Sound 1 if the saved number is not one of them. */
const chosen = <T>(list: T[], index: number) => list[index] ?? list[0];

export function connectionTone(connected: boolean) {
  if (!sounds.connections.on) return;
  const pair = chosen(CONNECTIONS, sounds.connections.tune);
  play("connections", connected ? pair.notes : pair.gone);
}
export function notificationTone() {
  if (sounds.notifications.on) play("notifications", chosen(NOTIFICATIONS, sounds.notifications.tune).notes);
}
export function alertTone() {
  if (sounds.alerts.on) play("alerts", chosen(ALERTS, sounds.alerts.tune).notes);
}
/** Plays a tune whether or not its kind is switched on; a device pair plays plugged in, then dropped. */
export function preview(kind: Kind, index = sounds[kind].tune) {
  play(kind, chosen(TUNES[kind], index).notes);
  if (kind === "connections") play(kind, chosen(CONNECTIONS, index).gone, 0.8);
}
