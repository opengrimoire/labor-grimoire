import { AppLine, connectToApp } from "./app-line";
import { browserOf } from "./browser";
import type { Outcome } from "./messages";
import { HELLO } from "./popup-line";

const app = new AppLine(connectToApp);

/** Tells the app that this browser reaches it. */
function greet(): Promise<Outcome> {
  const data: unknown = "userAgentData" in navigator ? navigator.userAgentData : undefined;
  return app.ask({ ask: "hello", browser: browserOf(data) });
}

chrome.runtime.onInstalled.addListener(() => {
  void greet();
});

chrome.runtime.onMessage.addListener((message: unknown, sender, answer: (outcome: Outcome) => void) => {
  // A script in a page can also send messages, and a page can take over its scripts. Only the popup is heard.
  if (sender.id !== chrome.runtime.id || sender.url !== chrome.runtime.getURL("popup.html")) return;
  if (message !== HELLO) return;
  void greet().then(answer);
  return true;
});
