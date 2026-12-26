import type { PageTools } from "./tools";
import { readJob } from "./job";

// A second press brings this file again. The tools of the first one stay, unless the extension changed.
const version = chrome.runtime.getManifest().version_name ?? "";
const tools: PageTools = { version, readJob };
if (globalThis.laborGrimoire?.version !== version) globalThis.laborGrimoire = tools;
