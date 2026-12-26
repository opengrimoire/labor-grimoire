import { AppLine, connectToApp } from "./app-line";
import { browserOf } from "./browser";
import { Filler } from "./filler";
import { readRequest, type Outcome, type Request } from "./messages";
import { browserPages } from "./pages";

const app = new AppLine(connectToApp);
const filler = new Filler((ask) => app.ask(ask), browserPages);

/** Says hello with the name of the browser, which only the worker looks for. */
function greet(): Promise<Outcome> {
  const data: unknown = "userAgentData" in navigator ? navigator.userAgentData : undefined;
  return app.ask({ ask: "hello", browser: browserOf(data) });
}

function answerTo(request: Request): Promise<Outcome> {
  switch (request.ask) {
    case "hello":
      return greet();
    case "save_job":
    case "jobs":
      return app.ask(request);
    case "fill":
      return filler.fill(request.tab, request.job);
    case "use":
      return filler.use(request.tab, request.position);
    case "keep":
      return filler.keep(request.tab, request.position);
    case "undo":
      return filler.undo(request.tab);
    case "filled":
      return filler.filled(request.tab);
    case "go_to":
      return filler.goTo(request.tab, request.position);
  }
}

/** A script in a page can also speak to the worker, and a page can take over its scripts. Only the popup is heard. */
function isPopup(sender: chrome.runtime.MessageSender | undefined): boolean {
  return sender?.id === chrome.runtime.id && sender.url === chrome.runtime.getURL("popup.html");
}

chrome.runtime.onInstalled.addListener(() => {
  void greet();
});

/** The popups that show a filled form, by the name of their line, which is the tab. */
const open = new Set<chrome.runtime.Port>();

chrome.runtime.onConnect.addListener((port) => {
  const tab = Number(port.name);
  if (!isPopup(port.sender) || !/^\d{1,15}$/u.test(port.name)) {
    port.disconnect();
    return;
  }
  open.add(port);
  port.onDisconnect.addListener(() => {
    open.delete(port);
    void filler.leave(tab, () => [...open].some(({ name }) => name === port.name));
  });
});

chrome.runtime.onMessage.addListener((message: unknown, sender, answer: (outcome: Outcome) => void) => {
  if (!isPopup(sender)) return;
  let request: Request;
  try {
    request = readRequest(message, "request");
  } catch (error) {
    console.error(error);
    answer({ is: "failed", why: "unreadable" });
    return;
  }
  void answerTo(request).then(answer);
  return true;
});
