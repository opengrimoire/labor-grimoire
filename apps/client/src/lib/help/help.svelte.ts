import { steps as shared, Steps } from "$lib/app/steps.svelte";
import {
  CoreError,
  type Backend,
  type FactKind,
  type Help,
  type HelpAsk,
  type HelpMark,
  type HelpProblem,
  type HelpProposal,
  type HelpSpot,
  type HelpTask,
  type Language,
} from "$lib/backend";
import type { AnswerDraft } from "$lib/jobs/drafts.svelte";
import { serverTrouble, type ServerTrouble } from "./server.svelte";

/** Why something of the help did not happen. `failed` is everything that is not about the help. */
export type HelpTrouble = HelpProblem | "failed";

/** What the person asked, while its window is open. */
export interface HelpRequest {
  readonly ask: HelpAsk;
  /** The text that leaves. It is not there when the core refused the request. */
  readonly help: Help | undefined;
  readonly trouble: HelpTrouble | undefined;
  /** The server of a model has the text, and the app waits for its answer. */
  readonly isSending: boolean;
  /** Why the server gave nothing to use. */
  readonly refusal: ServerTrouble | "no_answer" | undefined;
}

const troubleOf = (error: unknown): HelpTrouble =>
  error instanceof CoreError && error.problem.kind === "help" ? error.problem.detail : "failed";

/** The job or the file that a request is about. A translation is about the whole profile. */
const aboutOf = (ask: HelpAsk): string =>
  ask.task === "cv" ? ask.review : ask.task === "translate" ? "" : ask.job;

/** A place that can have one proposal at a time. */
function placeOf(ask: HelpAsk, about: string, spot: HelpSpot): string {
  switch (spot.kind) {
    case "fact":
      return [ask.task, about, spot.id, spot.language].join(" ");
    case "letter":
      return [ask.task, about, spot.place].join(" ");
    case "answer":
      return [ask.task, about, spot.key].join(" ");
    case "requirement":
      return [ask.task, about, String(spot.start), String(spot.end)].join(" ");
    case "cv":
      return [ask.task, about].join(" ");
  }
}

/** Something that a model proposes. The person can change its words before they use it. */
export class Offer {
  text = $state("");
  /** What no confirmed fact supports. The core does not take the text while there is something. */
  marks = $state.raw<readonly HelpMark[]>([]);
  trouble = $state.raw<HelpTrouble>();
  /** The fact that the person adds because a mark is true. */
  truth = $state.raw<AnswerDraft>();
  readonly spot: HelpSpot;
  readonly before: string;
  /** The facts that the proposal names. */
  readonly facts: readonly string[];
  /** The job or the file that it is about. */
  readonly about: string;
  readonly place: string;

  constructor(
    readonly ask: HelpAsk,
    /** Name of the request in the core. */
    readonly request: string,
    /** Position in the answer, which is its name in the core. */
    readonly index: number,
    { spot, before, after, marks, facts }: HelpProposal,
  ) {
    this.spot = spot;
    this.before = before;
    this.facts = facts;
    this.text = after;
    this.marks = marks;
    this.about = aboutOf(ask);
    this.place = placeOf(ask, this.about, spot);
  }
}

/** The help of a model. Nothing of it is stored: what the person does not use goes away with the app. */
export class HelpStore {
  request = $state.raw<HelpRequest>();
  offers = $state.raw<readonly Offer[]>([]);
  readonly #steps: Steps;
  #backend: Backend | undefined;

  constructor(steps = new Steps()) {
    this.#steps = steps;
  }

  start(backend: Backend): void {
    this.#backend = backend;
  }

  /** The proposals of a task that are still open, for one job or file when the task has one. */
  of(task: HelpTask, about = ""): readonly Offer[] {
    return this.offers.filter((offer) => offer.ask.task === task && offer.about === about);
  }

  /** Writes a request, and opens its window. Nothing leaves the device here. */
  async ask(ask: HelpAsk, language: Language): Promise<void> {
    this.close();
    const request = { ask, help: undefined, trouble: undefined, isSending: false, refusal: undefined };
    try {
      // What the person wrote just now counts too.
      await this.#steps.rest();
      this.request = { ...request, help: await this.#core.askHelp(ask, language) };
    } catch (error) {
      console.error(error);
      this.request = { ...request, trouble: troubleOf(error) };
    }
  }

  /** Reads the answer of the model. Its proposals then stand at their places, and the window closes. */
  async read(answer: string): Promise<boolean> {
    const { request } = this;
    if (!request?.help || request.isSending) return false;
    const { help } = request;
    try {
      const found = await this.#core.readHelp(help.id, answer);
      // The person closed the window in the meantime.
      if (this.request?.help !== help) return false;
      if (found.length === 0) {
        this.request = { ...request, trouble: "nothing", refusal: undefined };
        return false;
      }
      this.#offer(request.ask, help, found);
      return true;
    } catch (error) {
      console.error(error);
      if (this.request?.help === help)
        this.request = { ...request, trouble: troubleOf(error), refusal: undefined };
      return false;
    }
  }

  /**
   * Sends the text to the server of a model, and reads its answer. It ends as `read` does.
   *
   * @param address - The server that the person sees in the window.
   * @param model - The model that the person sees in the window, by its id.
   */
  async send(address: string, model: string): Promise<void> {
    const { request } = this;
    if (!request?.help || request.isSending) return;
    const { ask, help } = request;
    const show = (refusal: HelpRequest["refusal"], trouble?: HelpTrouble): void => {
      if (this.request?.help === help) this.request = { ask, help, trouble, isSending: false, refusal };
    };
    this.request = { ask, help, trouble: undefined, isSending: true, refusal: undefined };
    try {
      const found = await this.#core.sendHelp(help.id, address, model);
      if (this.request.help !== help) return;
      if (found.length === 0) show("no_answer");
      else this.#offer(ask, help, found);
    } catch (error) {
      const trouble = troubleOf(error);
      if (trouble === "failed") {
        const refusal = serverTrouble(error);
        const isStopped = typeof refusal === "object" && refusal.why === "stopped";
        if (!isStopped) console.error(error);
        show(isStopped ? undefined : refusal);
        return;
      }
      console.error(error);
      // What is wrong with the request itself has its own sentence. The rest is about the words of the model.
      const isAboutRequest = ["off", "gone", "old", "not_enough"].includes(trouble);
      if (isAboutRequest) show(undefined, trouble);
      else show("no_answer");
    }
  }

  /** Stops the sending. The window stays, so the person can send the text again or copy it. */
  async stop(): Promise<void> {
    const { request } = this;
    if (!request?.help || !request.isSending) return;
    try {
      await this.#core.stopHelp(request.help.id);
    } catch (error) {
      console.error(error);
    }
  }

  /** Closes the window without an answer. */
  close(): void {
    const { request } = this;
    this.request = undefined;
    if (request?.help) this.#end(request.help.id);
  }

  /** The person changed the words of a proposal. */
  async write(offer: Offer, text: string): Promise<boolean> {
    offer.text = text;
    offer.trouble = undefined;
    try {
      const marks = await this.#core.lookHelp(offer.request, offer.index, text);
      if (offer.text === text) offer.marks = marks;
    } catch (error) {
      console.error(error);
      if (offer.text === text) offer.trouble = troubleOf(error);
    }
    // The words are in the proposal, also when the core did not look at them.
    return true;
  }

  /** Puts a proposal in its place, if everything that it says has a fact. */
  use(offer: Offer): Promise<boolean> {
    return this.#change(offer, async () => {
      const step = await this.#core.useHelp(offer.request, offer.index, offer.text);
      offer.marks = step.marks;
      if (!step.moved) return undefined;
      await this.#steps.tell(step.moved);
      this.leave([offer]);
      return step.moved.view;
    });
  }

  /** Adds what the person says is true to the profile. The proposal then counts with it. */
  affirm(offer: Offer, truth: { entry: string | null; fact: FactKind; text: string }): Promise<boolean> {
    return this.#change(offer, async () => {
      const step = await this.#core.affirmHelp(offer.request, offer.index, offer.text, truth);
      offer.marks = step.marks;
      if (!step.moved) return undefined;
      await this.#steps.tell(step.moved);
      return step.moved.view;
    });
  }

  /** Forgets proposals. */
  leave(offers: readonly Offer[]): void {
    this.offers = this.offers.filter((offer) => !offers.includes(offer));
    const left = this.offers.map(({ request }) => request);
    offers
      .map(({ request }) => request)
      .filter((request, at, all) => all.indexOf(request) === at && !left.includes(request))
      .forEach((request) => {
        this.#end(request);
      });
  }

  /** Forgets everything, because the person turned the help off. */
  clear(): void {
    this.request = undefined;
    this.offers = [];
  }

  /** Puts proposals at their places, instead of the older ones there, and closes the window. */
  #offer(ask: HelpAsk, help: Help, found: readonly HelpProposal[]): void {
    const offers = found.map((proposal, index) => new Offer(ask, help.id, index, proposal));
    this.request = undefined;
    const places = offers.map(({ place }) => place);
    this.leave(this.offers.filter(({ place }) => places.includes(place)));
    this.offers = [...this.offers, ...offers];
  }

  async #change(offer: Offer, work: Parameters<Steps["change"]>[0]): Promise<boolean> {
    offer.trouble = undefined;
    let isRefused = false;
    const isDone = await this.#steps.change(async () => {
      try {
        return await work();
      } catch (error) {
        if (!(error instanceof CoreError) || error.problem.kind !== "help") throw error;
        // It is about this proposal, so its note says why.
        offer.trouble = error.problem.detail;
        isRefused = true;
        return undefined;
      }
    });
    if (!isDone) offer.trouble = "failed";
    return isDone && !isRefused;
  }

  #end(request: string): void {
    this.#core.endHelp(request).catch((error: unknown) => {
      // The core forgets old requests by itself.
      console.error(error);
    });
  }

  get #core(): Backend {
    if (!this.#backend) throw new Error("the core is not there yet");
    return this.#backend;
  }
}

export const help = new HelpStore(shared);
