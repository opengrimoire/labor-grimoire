import { untrack } from "svelte";
import type { CvPage } from "$lib/backend";

/** A page of a document that is ready to be seen. */
export interface Drawn {
  readonly page: CvPage;
  readonly image: HTMLImageElement;
}

/** Makes an image of a page. It has no text for a screen reader, because the lines over it have it. */
async function draw(page: CvPage): Promise<Drawn> {
  // As an image, the page can run nothing and ask for nothing.
  const address = URL.createObjectURL(new Blob([page.svg], { type: "image/svg+xml" }));
  const image = new Image();
  image.alt = "";
  image.src = address;
  try {
    await image.decode();
  } finally {
    URL.revokeObjectURL(address);
  }
  return { page, image };
}

/** The pages on the screen. The old ones stay until all the new ones are ready, so nothing blinks. */
export class Drawing {
  shown = $state.raw<readonly Drawn[]>([]);
  hasFailed = $state(false);
  #newest = 0;

  async show(pages: readonly CvPage[]): Promise<void> {
    this.#newest += 1;
    const mine = this.#newest;
    // An effect that asks for the pages must not run again when they are ready.
    const old = untrack(() => this.shown);
    try {
      const drawn = await Promise.all(
        pages.map(async (page, at) => {
          const before = old[at];
          return before?.page.svg === page.svg ? { page, image: before.image } : draw(page);
        }),
      );
      if (mine !== this.#newest) return;
      this.shown = drawn;
      this.hasFailed = false;
    } catch (error) {
      console.error(error);
      if (mine === this.#newest) this.hasFailed = true;
    }
  }
}
