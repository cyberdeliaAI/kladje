import { Compartment } from "@codemirror/state";

/**
 * An editor setting that can change while a document is open. Loading a document
 * starts a new editor state, so the setting remembers its current value and
 * every new state begins with it.
 */
export function adjustable(value) {
  const compartment = new Compartment();
  return {
    extension: () => compartment.of(value),
    set(next) {
      value = next;
      return compartment.reconfigure(next);
    },
  };
}
