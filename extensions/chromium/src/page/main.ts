import type { Reading } from "./form/read";
import { readForm } from "./form/read";
import { readJob } from "./job";
import type { PageTools } from "./tools";

/** The last reading. It stays here, because an element cannot leave its page. */
let reading: Reading | undefined;
let readings = 0;

// A second press brings this file again. The tools of the first one stay, unless the extension changed.
const version = chrome.runtime.getManifest().version_name ?? "";
const tools: PageTools = {
  version,
  readJob,
  readForm: () => {
    readings += 1;
    reading = readForm(readings);
    return reading.form;
  },
};
if (globalThis.laborGrimoire?.version !== version) globalThis.laborGrimoire = tools;
