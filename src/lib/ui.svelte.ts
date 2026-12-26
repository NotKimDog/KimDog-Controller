// Display preferences shared by every page.
export const ui = $state({ compactDensity: false, performanceMode: false, gaming: false, hidden: false });

/** Refresh rate while unfocused in Performance Mode. */
const BACKGROUND_MS = 500;
/** While a game has the focus: live readings still move, at ten a second. */
const GAMING_MS = 100;
/** While the window is in the tray or minimised. */
const HIDDEN_MS = 1000;

/** The shortest gap between two looks, given who has the focus. */
function floor() {
  if (ui.hidden || document.hidden) return HIDDEN_MS;
  if (document.hasFocus()) return 0;
  return ui.performanceMode ? BACKGROUND_MS : ui.gaming ? GAMING_MS : 0;
}

/** Stops animations when nobody is looking at them. */
export function rest() {
  const resting = ui.hidden || document.hidden || (ui.gaming && !document.hasFocus());
  document.documentElement.classList.toggle("resting", resting);
}

/**
 * Like setInterval, but eases off while a game is being played or the window is
 * out of sight. Returns the stop function.
 */
export function every(milliseconds: number, task: () => unknown): () => void {
  let timer: number;
  let last = 0;
  const tick = () => {
    const now = performance.now();
    const least = floor();
    if (now - last >= least) {
      last = now;
      void task();
    }
    // Waking less often saves more than skipping the work does.
    timer = window.setTimeout(tick, Math.max(milliseconds, least));
  };
  timer = window.setTimeout(tick, milliseconds);
  return () => window.clearTimeout(timer);
}

/** `every` with its arguments the way round `setInterval` takes them. */
export const repeat = (task: () => unknown, milliseconds: number) => every(milliseconds, task);
