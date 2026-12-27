// Display preferences shared by every page.
export const ui = $state({ compactDensity: false, compactSidebar: false, performanceMode: false, gaming: false, hidden: false });

/** Refresh rate while unfocused in Performance Mode. */
const BACKGROUND_MS = 500;
/** While the window is in the tray or minimised. */
const HIDDEN_MS = 1000;

/** The shortest gap between two looks. A window on show keeps its pace while a game has the focus. */
function floor() {
  if (ui.hidden || document.hidden) return HIDDEN_MS;
  if (document.hasFocus()) return 0;
  return ui.performanceMode ? BACKGROUND_MS : 0;
}

/** Stops animations when nobody is looking at them. */
export function rest() {
  const resting = ui.hidden || document.hidden;
  document.documentElement.classList.toggle("resting", resting);
}

/**
 * Like setInterval, but eases off while the window is out of sight, or in the
 * background with Performance Mode on. Returns the stop function.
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
