import { mount } from "svelte";
import type { Language } from "$lib/backend/profile";
import { systemLanguage } from "$lib/texts/language";
import { isOld } from "./newer";
import "./page/tools";
import PopupPage from "./Popup.svelte";
import { Popup } from "./popup-view.svelte";
import { en, type Texts } from "./texts/en";
import { es } from "./texts/es";
import "./popup.css";

const CATALOGS: Readonly<Record<Language, Texts>> = { en, es };

/** The page under the popup. The press on the button of the extension gives access to it. */
const tab = chrome.tabs.query({ active: true, currentWindow: true }).then(([active]) => active);

/** Brings the tools into the page, in a world that its scripts cannot reach, and reads the job. */
async function readJob(): Promise<unknown> {
  const tabId = (await tab)?.id;
  if (tabId === undefined) throw new Error("there is no page");
  await chrome.scripting.executeScript({ target: { tabId }, files: ["page.js"] });
  const [found] = await chrome.scripting.executeScript({
    target: { tabId },
    func: () => globalThis.laborGrimoire?.readJob(),
  });
  return found?.result;
}

const target = document.getElementById("popup");
if (!target) throw new Error("popup.html has no #popup element");

const language = systemLanguage();
document.documentElement.lang = language;
document.documentElement.dataset["theme"] = matchMedia("(prefers-color-scheme: dark)").matches
  ? "dark"
  : "light";

const popup = new Popup({
  address: async () => (await tab)?.url,
  readJob,
  send: (request) => chrome.runtime.sendMessage(request),
  isOld: () =>
    isOld(chrome.runtime.getManifest(), async () => {
      const manifest = await fetch(chrome.runtime.getURL("manifest.json"), { cache: "no-store" });
      return manifest.json();
    }),
});

mount(PopupPage, {
  target,
  props: {
    t: CATALOGS[language],
    language,
    popup,
    onrenew: () => {
      chrome.runtime.reload();
    },
  },
});
void popup.open();
