// What a device page last read, so opening it again shows that at once while it
// checks the hardware in the background. Kept only while the app is running.
const kept = new Map<string, unknown>();

export const recall = <T>(key: string) => kept.get(key) as T | undefined;
export const keep = <T>(key: string, value: T) => void kept.set(key, value);
