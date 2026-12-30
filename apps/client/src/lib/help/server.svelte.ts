import {
  CoreError,
  type Backend,
  type ModelView,
  type NewServer,
  type ServerProblem,
  type ServerView,
} from "$lib/backend";
import type { Texts } from "$lib/texts/en";

/** Why something with the server did not happen. `failed` is everything that is not about the server. */
export type ServerTrouble = ServerProblem | "failed";

export const serverTrouble = (error: unknown): ServerTrouble =>
  error instanceof CoreError && error.problem.kind === "server" ? error.problem.detail : "failed";

/** Says a trouble with one sentence. */
export function sayServer(t: Texts["help"]["server"], trouble: ServerTrouble): string {
  if (trouble === "failed") return t.failed;
  return "status" in trouble ? t.refused(String(trouble.status)) : t.problems[trouble.why];
}

/** The server of a model that the person connected with an own key. The key never comes back from the core. */
export class ServerStore {
  view = $state.raw<ServerView>({ state: "none" });
  /** The models, after the person asked for them. */
  models = $state.raw<readonly ModelView[]>([]);
  trouble = $state.raw<ServerTrouble>();
  /** The system did not delete the key before. */
  isKeyLeft = $state(false);
  isBusy = $state(false);
  #backend: Backend | undefined;

  start(backend: Backend): void {
    this.#backend = backend;
  }

  /** Reads what the core has. Nothing leaves the device. */
  async load(): Promise<void> {
    await this.#do(async (core) => {
      this.view = await core.server();
    });
  }

  /** Connects a server, and shows its models. */
  connect(server: NewServer): Promise<boolean> {
    return this.#do(async (core) => {
      const step = await core.connectServer(server);
      this.view = step.server;
      this.isKeyLeft = step.is_key_left;
      // The core still has the list of just now.
      await this.#list(core);
    });
  }

  /** Asks the server for its models. */
  async list(): Promise<void> {
    await this.#do((core) => this.#list(core));
  }

  async choose(id: string): Promise<void> {
    await this.#do(async (core) => {
      this.view = await core.chooseModel(id);
    });
  }

  async disconnect(): Promise<void> {
    await this.#do(async (core) => {
      const step = await core.disconnectServer();
      this.view = step.server;
      this.isKeyLeft = step.is_key_left;
      this.models = [];
    });
  }

  async #list(core: Backend): Promise<void> {
    const models = await core.serverModels();
    this.models = models.toSorted((one, other) => one.name.localeCompare(other.name));
  }

  /** Does one thing at a time. */
  async #do(work: (core: Backend) => Promise<void>): Promise<boolean> {
    if (this.isBusy) return false;
    this.isBusy = true;
    this.trouble = undefined;
    try {
      if (!this.#backend) throw new Error("the core is not there yet");
      await work(this.#backend);
      return true;
    } catch (error) {
      console.error(error);
      this.trouble = serverTrouble(error);
      return false;
    } finally {
      this.isBusy = false;
    }
  }
}

export const server = new ServerStore();
