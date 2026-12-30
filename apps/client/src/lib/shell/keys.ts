/** What a shortcut does, with its keys. The first keys of a line are the ones that the interface shows. */
export const KEYS = {
  settings: ["Ctrl+,"],
  shortcuts: ["F1"],
  theme: ["Ctrl+Shift+L"],
  undo: ["Ctrl+Z"],
  redo: ["Ctrl+Shift+Z", "Ctrl+Y"],
  newTab: ["Ctrl+T"],
  goTo: ["Ctrl+L", "F6"],
  closeTab: ["Ctrl+W"],
  reopenTab: ["Ctrl+Shift+T"],
  nextTab: ["Ctrl+Tab", "Ctrl+PageDown"],
  previousTab: ["Ctrl+Shift+Tab", "Ctrl+PageUp"],
  tabAt: ["Alt+1"],
  lastTab: ["Alt+9"],
  newJob: ["Ctrl+N"],
  search: ["Ctrl+F"],
  closeWindow: ["Ctrl+Shift+W"],
} as const satisfies Record<string, readonly string[]>;
export type Shortcut = keyof typeof KEYS;

/** The parts of a keyboard event that say which keys are down. */
type Pressed = Pick<KeyboardEvent, "key" | "code" | "ctrlKey" | "shiftKey" | "altKey" | "metaKey">;

/** Name of the pressed keys, as in `KEYS`. */
export function keysOf({ key, code, ctrlKey, shiftKey, altKey, metaKey }: Pressed): string {
  // Another keyboard layout can give another sign for the same digit.
  const digit = altKey ? /^Digit([1-9])$/u.exec(code)?.[1] : undefined;
  const name = digit ?? (key.length === 1 ? key.toUpperCase() : key);
  return [ctrlKey && "Ctrl", altKey && "Alt", shiftKey && "Shift", metaKey && "Meta", name]
    .filter((part) => part !== false)
    .join("+");
}

/** What the pressed keys do, and nothing when they are not a shortcut. */
export function shortcutOf(event: Pressed): { readonly name: Shortcut; readonly at?: number } | undefined {
  const pressed = keysOf(event);
  const at = /^Alt\+([1-8])$/u.exec(pressed)?.[1];
  if (at !== undefined) return { name: "tabAt", at: Number(at) - 1 };
  for (const [name, keys] of Object.entries(KEYS)) {
    if ((keys as readonly string[]).includes(pressed)) return { name: name as Shortcut };
  }
  return undefined;
}
