import type { Failure } from "../messages";

const failures: Readonly<Record<Failure, string>> = {
  unconnected: "This browser does not reach the app. Open Labor Grimoire, and connect it in Settings.",
  closed: "Labor Grimoire is not open, or it cannot use its data.",
  old_app: "Labor Grimoire is older than this extension. Update the app.",
  old_extension: "This extension is older than the app. Open Labor Grimoire, then load the extension again.",
  unreadable: "The app and the extension do not understand each other. Update the app.",
  too_large: "This page has too much text.",
  not_kept: "Labor Grimoire cannot save anything now. Open it to see why.",
  refused: "Labor Grimoire does not accept this content.",
  not_ready: "The files of this application are not ready yet.",
  no_job: "This application is not in Labor Grimoire any more.",
  changed: "The files changed. Try again.",
  full: "Too many jobs wait for the app. Open Labor Grimoire to bring them in.",
};

export const en = {
  open: "Connected to Labor Grimoire.",
  old: "The app has a new version of this extension.",
  renew: "Use the new version",
  failures,
};

export type Texts = typeof en;
