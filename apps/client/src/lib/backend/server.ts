import { array, boolean, integer, object, oneOf, string, variant, type Infer, type Schema } from "./schema";

/** How a server wants its questions. They match `Dialect` in `crates/lg-sources/src/net/model.rs`. */
export const DIALECTS = ["compatible", "anthropic"] as const;
export type Dialect = (typeof DIALECTS)[number];

/** Where the key of a server is. They match `KeyPlace` in `crates/lg-app/src/keys.rs`. */
export const KEY_PLACES = ["none", "system", "memory"] as const;
export type KeyPlace = (typeof KEY_PLACES)[number];

/** Why a server does not help, without the refusals that only have a number. */
export const SERVER_PROBLEMS = [
  "no_server",
  "no_model",
  "key_gone",
  "key_locked",
  "stopped",
  "question_cut",
  "address",
  "not_safe",
  "no_key",
  "key",
  "credit",
  "not_found",
  "busy",
  "too_long",
  "cut",
  "declined",
  "too_large",
  "too_slow",
  "unreadable",
  "unreachable",
] as const;

const named = object({ why: oneOf(...SERVER_PROBLEMS) });
const refused = object({ why: oneOf("refused"), status: integer });
export type ServerProblem = Infer<typeof named> | Infer<typeof refused>;

/** Reads `ServerProblem` in `crates/lg-app/src/server.rs`. */
export const serverProblem: Schema<ServerProblem> = (value, path) =>
  typeof value === "object" && value !== null && "status" in value
    ? refused(value, path)
    : named(value, path);

const server = object({
  dialect: oneOf(...DIALECTS),
  address: string,
  host: string,
  key: oneOf(...KEY_PLACES),
});
const model = object({ id: string, name: string });

/** Reads the list of `ModelView` in `crates/lg-app/src/server.rs`. */
export const models = array(model);

/** Reads `ServerView` in `crates/lg-app/src/server.rs`. */
export const serverView = variant("state", {
  none: object({ state: oneOf("none") }),
  no_model: object({ state: oneOf("no_model"), server }),
  ready: object({ state: oneOf("ready"), server, model }),
  key_missing: object({ state: oneOf("key_missing"), server }),
});

/** Reads `ServerStep` in `crates/lg-app/src/server.rs`. */
export const serverStep = object({ server: serverView, is_key_left: boolean });

export type ServerInfo = Infer<typeof server>;
export type ModelView = Infer<typeof model>;
export type ServerView = Infer<typeof serverView>;
export type ServerStep = Infer<typeof serverStep>;

/** What the person types to connect a server. It matches `NewServer` in `crates/lg-app/src/server.rs`. */
export interface NewServer {
  readonly dialect: Dialect;
  readonly address: string;
  /** Empty for a server that needs none. */
  readonly key: string;
}
