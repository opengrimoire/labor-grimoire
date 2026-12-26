import { array, string } from "$lib/backend/schema";
import { AppLine, connectToApp } from "./app-line";
import { browserOf } from "./browser";
import { Filler, type Job } from "./filler";
import { FormSites } from "./form-sites";
import { readRequest, type FillResult, type Outcome, type Request } from "./messages";
import { browserPages } from "./pages";

const app = new AppLine(connectToApp);
const sites = new FormSites({
  sites: array(string)(chrome.runtime.getManifest().optional_host_permissions, "optional_host_permissions"),
  has: (site) => chrome.permissions.contains({ origins: [site] }),
  stayAwake: () => void chrome.runtime.getPlatformInfo(),
});
const filler = new Filler((ask) => app.ask(ask), browserPages, sites);

/** Says hello with the name of the browser, which only the worker looks for. */
function greet(): Promise<Outcome> {
  const data: unknown = "userAgentData" in navigator ? navigator.userAgentData : undefined;
  return app.ask({ ask: "hello", browser: browserOf(data) });
}

/** The lines of the popups that show a form. The name of a line is the tab. */
const open = new Set<chrome.runtime.Port>();

/** Takes the marks off the page, unless a popup shows it. */
function leave(tab: number): Promise<void> {
  return filler.leave(tab, () => [...open].some(({ name }) => name === String(tab)));
}

/** Fills the form when the person allows its site. The question of the browser can close the popup, and the fill goes on. */
async function fillAllowed(tab: number, job: Job, site: string): Promise<Outcome> {
  if (!(await sites.allowed(site)))
    return { is: "done", value: { is: "elsewhere", site } satisfies FillResult };
  const filled = await filler.fill(tab, job);
  void leave(tab);
  return filled;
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
    case "fill_allowed":
      return fillAllowed(request.tab, request.job, request.site);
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

chrome.permissions.onAdded.addListener(({ origins }) => {
  sites.allow(origins ?? []);
});

chrome.runtime.onInstalled.addListener(() => {
  void greet();
});

chrome.runtime.onConnect.addListener((port) => {
  const tab = Number(port.name);
  if (!isPopup(port.sender) || !/^\d{1,15}$/u.test(port.name)) {
    port.disconnect();
    return;
  }
  open.add(port);
  port.onDisconnect.addListener(() => {
    open.delete(port);
    void leave(tab);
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
