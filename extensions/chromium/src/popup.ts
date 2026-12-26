import { mount } from "svelte";
import type { Language } from "$lib/backend/profile";
import { systemLanguage } from "$lib/texts/language";
import Popup from "./Popup.svelte";
import { isOld, reach } from "./popup-line";
import { en, type Texts } from "./texts/en";
import { es } from "./texts/es";
import "./popup.css";

const CATALOGS: Readonly<Record<Language, Texts>> = { en, es };

const target = document.getElementById("popup");
if (!target) throw new Error("popup.html has no #popup element");

const language = systemLanguage();
document.documentElement.lang = language;
document.documentElement.dataset["theme"] = matchMedia("(prefers-color-scheme: dark)").matches
  ? "dark"
  : "light";

mount(Popup, {
  target,
  props: {
    t: CATALOGS[language],
    reached: reach((message) => chrome.runtime.sendMessage(message)),
    old: isOld(chrome.runtime.getManifest(), async () => {
      const manifest = await fetch(chrome.runtime.getURL("manifest.json"), { cache: "no-store" });
      return manifest.json();
    }),
    onrenew: () => {
      chrome.runtime.reload();
    },
  },
});
