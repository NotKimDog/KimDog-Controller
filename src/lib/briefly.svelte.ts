/** Clears a "Saved" line a few seconds after it appears. */
export function briefly(text: () => string, clear: () => void) {
  $effect(() => {
    if (!text()) return;
    const timer = window.setTimeout(clear, 3000);
    return () => window.clearTimeout(timer);
  });
}
