import type { PageTools } from "./page/tools";

export type Tool = Exclude<keyof PageTools, "version">;

/** One document of a tab. After the person goes to another page it does not exist any more. */
export interface Place {
  readonly tab: number;
  readonly document: string;
}

/** What a tool answered in one document. Nobody checked it yet. */
export interface Found {
  readonly place: Place;
  readonly result: unknown;
}

/** The tools of the extension in the pages of the browser. */
export interface Pages {
  /** Uses a tool in the page and in those of its frames that the browser allows. */
  readonly inAll: <K extends Tool>(
    tab: number,
    tool: K,
    ...input: Parameters<PageTools[K]>
  ) => Promise<Found[]>;
  /** Uses a tool in one document. It fails when the document is gone. */
  readonly inOne: <K extends Tool>(
    place: Place,
    tool: K,
    ...input: Parameters<PageTools[K]>
  ) => Promise<unknown>;
}

/** Runs inside the page, so it can use nothing from this file. */
function use(tool: string, input: readonly unknown[]): unknown {
  const tools = globalThis.laborGrimoire as unknown as
    Readonly<Record<string, (...input: readonly unknown[]) => unknown>> | undefined;
  return tools?.[tool]?.(...input);
}

/** Brings the tools into the pages of the browser, in a world that their scripts cannot reach. */
export const browserPages: Pages = {
  async inAll(tab, tool, ...input) {
    const target = { tabId: tab, allFrames: true };
    await chrome.scripting.executeScript({ target, files: ["page.js"] });
    const found = await chrome.scripting.executeScript({ target, func: use, args: [tool, input] });
    return found.map(({ documentId, result }) => ({ place: { tab, document: documentId }, result }));
  },
  async inOne({ tab, document }, tool, ...input) {
    const target = { tabId: tab, documentIds: [document] };
    const [found] = await chrome.scripting.executeScript({ target, func: use, args: [tool, input] });
    return found?.result;
  },
};
