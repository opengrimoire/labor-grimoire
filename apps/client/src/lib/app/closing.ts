import type { Backend } from "$lib/backend";

/** Something that stores what the person did, one thing after another. */
interface Store {
  /** Ends when nothing waits. */
  rest(): Promise<void>;
}

/** Closes the window when the person asks for it, after the last text is stored. */
export async function closeWhenStored(backend: Backend, stores: readonly Store[]): Promise<void> {
  await backend.closing();
  // Some fields store their text when the person leaves them.
  if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
  await Promise.all(stores.map((store) => store.rest()));
  await backend.closeWindow();
}
