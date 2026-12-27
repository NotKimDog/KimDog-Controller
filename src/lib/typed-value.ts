// Lets the number beside a slider be clicked to type one in. The typed value goes
// through the slider itself, so it applies and saves exactly as dragging does.

function sliderBeside(node: HTMLElement) {
  for (let parent = node.parentElement; parent; parent = parent.parentElement) {
    const slider = parent.querySelector<HTMLInputElement>('input[type="range"]');
    if (slider) return slider;
  }
  return null;
}

// The setting's name, without the number, the "i" or anything else around it.
function nameOf(node: HTMLElement, slider: HTMLInputElement) {
  const given = slider.getAttribute("aria-label");
  if (given) return given;
  const around = (node.closest("label") ?? node.parentElement)?.cloneNode(true) as HTMLElement | undefined;
  around?.querySelectorAll("output, [data-typed], .tip, .bubble, input, select, button, small, b, em").forEach((part) => part.remove());
  return around?.textContent?.trim() || "Value";
}

function element<K extends keyof HTMLElementTagNameMap>(tag: K, text = "", className = "") {
  const made = document.createElement(tag);
  made.textContent = text;
  made.className = className;
  return made;
}

/** `scale` is for numbers shown bigger than the slider holds them, such as 0–1 shown as a percentage. */
export function typed(node: HTMLElement, scale = 1) {
  let dialog: HTMLDialogElement | null = null;

  const shown = (value: string | number) => Number((Number(value) * scale).toFixed(4));

  function close() {
    const open = dialog;
    dialog = null;
    open?.close();
    open?.remove();
  }

  function set(slider: HTMLInputElement, value: number) {
    if (value === shown(slider.value)) return;
    // Any number inside the limits, not only the ones the slider stops on.
    const step = slider.step;
    const places = (String(Number(step || 1) * scale).split(".")[1] ?? "").length;
    slider.step = "any";
    slider.value = String(Number((Number(value.toFixed(places)) / scale).toFixed(4)));
    slider.dispatchEvent(new Event("input", { bubbles: true }));
    slider.dispatchEvent(new Event("change", { bubbles: true }));
    slider.step = step;
  }

  function open(event: Event) {
    const slider = sliderBeside(node);
    // Inside a label, the click must not also act on the slider.
    event.preventDefault();
    event.stopPropagation();
    if (dialog || !slider || slider.matches(":disabled")) return;

    const low = shown(slider.min || 0);
    const high = shown(slider.max || 100);
    const unit = /^[+-]?[\d.]/.test(node.textContent?.trim() ?? "") ? node.textContent!.trim().replace(/^[+-]?[\d.]+/, "").trim() : "";
    const written = (value: number) => unit ? `${value}${/^[%°×]/.test(unit) ? "" : " "}${unit}` : String(value);

    const made = element("dialog", "", "value-dialog");
    const form = element("form");
    const name = nameOf(node, slider);
    const title = element("h2", name);
    const limits = element("div", "", "limits");
    for (const [label, value] of [["Minimum", low], ["Maximum", high], ["Now", shown(slider.value)]] as const) {
      const limit = element("p");
      limit.append(element("small", label), element("b", written(value)));
      limits.append(limit);
    }
    const input = element("input");
    input.type = "number";
    input.step = "any";
    input.value = String(shown(slider.value));
    input.setAttribute("aria-label", name);
    const field = element("label", "", "field");
    field.append(input, element("span", unit));
    const warning = element("p", "", "warning");
    warning.setAttribute("role", "alert");
    const cancel = element("button", "Cancel");
    cancel.type = "button";
    const apply = element("button", "Apply", "primary");
    const actions = element("div", "", "actions");
    actions.append(cancel, apply);
    form.noValidate = true;
    form.append(title, limits, field, warning, actions);
    made.append(form);

    const inside = () => input.value.trim() !== "" && Number(input.value) >= low && Number(input.value) <= high;
    input.addEventListener("input", () => {
      apply.disabled = !inside();
      warning.textContent = apply.disabled ? `Type a number from ${low} to ${high}.` : "";
    });
    // Enter submits; Escape, Cancel and a click outside all leave the old number.
    form.addEventListener("submit", (submit) => {
      submit.preventDefault();
      if (!inside()) return;
      const value = Number(input.value);
      close();
      if (slider.isConnected) set(slider, value);
    });
    cancel.addEventListener("click", close);
    made.addEventListener("cancel", close);
    made.addEventListener("click", (click) => { if (click.target === made) close(); });

    dialog = made;
    document.body.append(made);
    made.showModal();
    input.focus();
    input.select();
  }

  const keys = (event: KeyboardEvent) => { if (event.key === "Enter" || event.key === " ") open(event); };

  node.dataset.typed = "";
  node.tabIndex = 0;
  node.setAttribute("role", "button");
  node.title ||= "Click to type a value";
  node.addEventListener("click", open);
  node.addEventListener("keydown", keys);

  return {
    update(next = 1) { scale = next; },
    destroy() {
      close();
      node.removeEventListener("click", open);
      node.removeEventListener("keydown", keys);
    },
  };
}
