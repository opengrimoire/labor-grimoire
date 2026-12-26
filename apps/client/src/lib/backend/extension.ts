import { array, nullable, object, oneOf, string, variant, type Infer } from "./schema";

/** The browsers that can have the extension. They match `Browser` in `crates/lg-app/src/extension.rs`. */
export const BROWSERS = ["chrome", "chromium", "brave", "edge"] as const;

/** Reads `BrowserState` in `crates/lg-app/src/extension.rs`. */
const state = variant("is", {
  apart: object({ is: oneOf("apart") }),
  found: object({ is: oneOf("found") }),
  failed: object({ is: oneOf("failed") }),
  ready: object({ is: oneOf("ready") }),
  seen: object({ is: oneOf("seen"), on: string }),
});

/** Reads `ExtensionView` in `crates/lg-app/src/extension.rs`. */
export const extensionView = object({
  folder: nullable(string),
  browsers: array(object({ browser: oneOf(...BROWSERS), state })),
});

export type Browser = (typeof BROWSERS)[number];
export type BrowserState = Infer<typeof state>;
export type ExtensionView = Infer<typeof extensionView>;
