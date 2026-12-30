import { flushSync, mount } from "svelte";
import { closing } from "$lib/app/closing.svelte";
import { preferences } from "$lib/app/preferences.svelte";
import { steps } from "$lib/app/steps.svelte";
import { loadBackend } from "$lib/backend";
import { library } from "$lib/answers/library.svelte";
import { opener } from "$lib/find/saving.svelte";
import { companies, remote } from "$lib/find/shared.svelte";
import { help } from "$lib/help/help.svelte";
import { server } from "$lib/help/server.svelte";
import { cv } from "$lib/jobs/cv.svelte";
import { files } from "$lib/jobs/files.svelte";
import { form } from "$lib/jobs/form.svelte";
import { journal } from "$lib/jobs/journal.svelte";
import { sent } from "$lib/jobs/sent.svelte";
import { letter } from "$lib/jobs/letter.svelte";
import { reading } from "$lib/jobs/reading.svelte";
import { jobs } from "$lib/jobs/store.svelte";
import { profile } from "$lib/profile/store.svelte";
import { extension } from "$lib/settings/browsers.svelte";
import { everything } from "$lib/settings/everything.svelte";
import { shipped } from "$lib/settings/shipped.svelte";
import { today } from "$lib/today/store.svelte";
import App from "./App.svelte";
import "./app.css";

const target = document.getElementById("app");
if (!target) throw new Error("index.html has no #app element");

const backend = await loadBackend();
await preferences.load(backend);
if (import.meta.env.MODE === "sample" && location.hash === "#pieces") {
  // The shared pieces, for the eyes of a developer. The build tool removes this branch from a release.
  const { default: Pieces } = await import("./dev/Pieces.svelte");
  mount(Pieces, { target });
} else {
  jobs.start(backend);
  reading.start(backend);
  cv.start(backend);
  files.start(backend);
  form.start(backend);
  journal.start(backend);
  sent.start(backend);
  letter.start(backend);
  library.start(backend);
  today.start(backend);
  companies.start(backend);
  remote.start(backend);
  opener.start(backend);
  extension.start(backend);
  help.start(backend);
  server.start(backend);
  void shipped.start(backend);
  everything.start(backend, [preferences, steps, library], () => {
    location.reload();
  });
  // The first page depends on both.
  await Promise.all([profile.load(backend), jobs.load()]);
  void today.load();
  void jobs.watch();
  mount(App, { target, props: { frame: backend.window } });
}
flushSync();
await Promise.all([closing.watch(backend, [preferences, steps, library]), backend.showWindow()]);
