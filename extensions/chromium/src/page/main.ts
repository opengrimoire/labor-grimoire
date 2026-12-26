import { OpenForm } from "./form/fill";
import { readJob } from "./job";
import type { PageTools } from "./tools";

/** The last form. It stays here, because an element cannot leave its page. */
let form: OpenForm | undefined;
let forms = 0;
let shown = "";
let isBusy = false;

/** Finds the form of a request. A newer reading has other positions. */
function formOf(id: number): OpenForm {
  if (!form || id !== forms) throw new Error("the page has a newer form");
  return form;
}

/** Runs one change at a time. */
async function alone<T>(change: () => Promise<T>): Promise<T> {
  if (isBusy) throw new Error("the extension is still writing");
  isBusy = true;
  try {
    return await change();
  } finally {
    isBusy = false;
  }
}

// A second press brings this file again. The tools of the first one stay, unless the extension changed.
const version = chrome.runtime.getManifest().version_name ?? "";
const tools: PageTools = {
  version,
  readJob,
  readForm: () => {
    if (isBusy) throw new Error("the extension is still writing");
    form?.unmark();
    forms += 1;
    shown = "";
    form = new OpenForm(forms);
    return form.form;
  },
  openLists: (id, positions) => alone(() => formOf(id).openLists(positions)),
  write: (id, writings, isChosen) => alone(() => formOf(id).write(writings, isChosen)),
  states: (id, positions) => positions.map((position) => formOf(id).state(position)),
  answer: (id, position) => formOf(id).answer(position),
  undo: (id) => alone(() => formOf(id).undo()),
  goTo: (id, position) => formOf(id).goTo(position),
  unmark: (id) => {
    formOf(id).unmark();
  },
  remember: (id, value) => {
    formOf(id);
    shown = value;
  },
  remembered: () => shown,
};
if (globalThis.laborGrimoire?.version !== version) globalThis.laborGrimoire = tools;
