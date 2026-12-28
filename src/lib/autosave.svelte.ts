// Settings save themselves a moment after they stop changing, so no page has a
// Save button to forget.
import { onDestroy, untrack } from "svelte";

// A slider still held down has not been decided yet.
let holding = false;
addEventListener("pointerdown", (event) => holding = event.target instanceof HTMLInputElement && event.target.type === "range", true);
for (const end of ["pointerup", "pointercancel", "blur"]) addEventListener(end, () => holding = false, true);
export const sliderHeld = () => holding;

/**
 * `value` is what is on screen and `start` what is saved when it first appears.
 * Writes go one at a time, and leaving the page sends a change still waiting.
 * When `value` goes away, a waiting change is dropped unless `keep` says to send it.
 */
export function autosave<T>(value: () => T | null, start: () => unknown, write: (value: T) => Promise<unknown>, keep: (waiting: T) => boolean = () => false) {
  let kept: string | null = null;
  let waiting: string | null = null;
  let timer: number | undefined;
  let writing: Promise<unknown> = Promise.resolve();

  function flush() {
    window.clearTimeout(timer);
    if (waiting === null) return;
    const next = waiting;
    waiting = null;
    kept = next;
    // The write shows its own errors, and the next change tries again.
    writing = writing.then(() => write(JSON.parse(next) as T)).catch(() => {});
  }

  /** Waits for a held slider to be let go. */
  function settle() {
    if (sliderHeld()) timer = window.setTimeout(settle, 100);
    else flush();
  }

  $effect(() => {
    const now = value();
    // Reading it all here is what makes any change inside it count.
    const text = now === null ? null : JSON.stringify(now);
    untrack(() => {
      if (text === null) {
        if (waiting !== null && keep(JSON.parse(waiting) as T)) flush();
        else window.clearTimeout(timer);
        waiting = kept = null;
        return;
      }
      kept ??= JSON.stringify(start() ?? now);
      window.clearTimeout(timer);
      waiting = text === kept ? null : text;
      if (waiting !== null) timer = window.setTimeout(settle, 400);
    });
  });
  onDestroy(flush);
}
