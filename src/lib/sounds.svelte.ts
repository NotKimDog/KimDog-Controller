// A short tone when gear is plugged in or pulled out. Off until switched on.
const KEY = "connectionSounds";

export const sounds = $state({ connections: localStorage.getItem(KEY) === "on" });

export function setConnectionSounds(on: boolean) {
  sounds.connections = on;
  localStorage.setItem(KEY, on ? "on" : "off");
  if (on) connectionTone(true);
}

/** Two notes: rising for connected, falling for disconnected. */
export function connectionTone(connected: boolean) {
  if (!sounds.connections) return;
  const audio = new AudioContext();
  const notes = connected ? [587, 880] : [880, 440];
  notes.forEach((pitch, index) => {
    const note = audio.createOscillator(), volume = audio.createGain();
    const at = audio.currentTime + index * 0.12;
    note.frequency.value = pitch;
    volume.gain.setValueAtTime(0.0001, at);
    volume.gain.exponentialRampToValueAtTime(0.12, at + 0.02);
    volume.gain.exponentialRampToValueAtTime(0.0001, at + 0.16);
    note.connect(volume).connect(audio.destination);
    note.start(at);
    note.stop(at + 0.18);
  });
  window.setTimeout(() => void audio.close(), 700);
}
