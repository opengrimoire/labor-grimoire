import { AppLine, connectToApp } from "./app-line";
import { browserOf } from "./browser";
import { readRequest, type Ask, type Outcome, type Request } from "./messages";

const app = new AppLine(connectToApp);

/** Completes a request with what only the worker knows. */
function complete(request: Request): Ask {
  if (request.ask !== "hello") return request;
  const data: unknown = "userAgentData" in navigator ? navigator.userAgentData : undefined;
  return { ask: "hello", browser: browserOf(data) };
}

chrome.runtime.onInstalled.addListener(() => {
  void app.ask(complete({ ask: "hello" }));
});

chrome.runtime.onMessage.addListener((message: unknown, sender, answer: (outcome: Outcome) => void) => {
  // A script in a page can also send messages, and a page can take over its scripts. Only the popup is heard.
  if (sender.id !== chrome.runtime.id || sender.url !== chrome.runtime.getURL("popup.html")) return;
  let request: Request;
  try {
    request = readRequest(message, "request");
  } catch (error) {
    console.error(error);
    answer({ is: "failed", why: "unreadable" });
    return;
  }
  void app.ask(complete(request)).then(answer);
  return true;
});
