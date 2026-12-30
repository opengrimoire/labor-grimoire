import type { IncomingMessage, ServerResponse } from "node:http";
import type { Plugin, PreviewServer, ViteDevServer } from "vite";
import { Core } from "./core";

/** The page of the invented data sends its commands here. It matches `ADDRESS` in `src/lib/backend/sample.ts`. */
const ADDRESS = "/core";
/** The status of a command that failed as it can in the desktop app. */
const FAILED = 422;

async function readBody(request: IncomingMessage): Promise<string> {
  const parts: Buffer[] = [];
  for await (const part of request) parts.push(part as Buffer);
  return Buffer.concat(parts).toString("utf8");
}

async function answer(core: Core, request: IncomingMessage, response: ServerResponse): Promise<void> {
  // The body is JSON in one line, because JSON has no line break outside of its texts.
  const found = await core.ask((await readBody(request)).replaceAll(/[\r\n]+/gu, " "));
  response.setHeader("Content-Type", "wrong" in found ? "text/plain" : "application/json");
  response.statusCode = "done" in found ? 200 : "failed" in found ? FAILED : 500;
  response.end("wrong" in found ? found.wrong : JSON.stringify("done" in found ? found.done : found.failed));
}

/** Gives the page of the invented data the same core as the desktop app. It works only on a development server. */
export function core(): Plugin {
  const serve = ({
    middlewares,
    httpServer,
  }: Pick<PreviewServer | ViteDevServer, "middlewares" | "httpServer">): void => {
    const program = new Core();
    httpServer?.once("close", () => {
      void program.close();
    });
    middlewares.use(ADDRESS, (request, response, next) => {
      answer(program, request, response).catch(next);
    });
  };
  return {
    name: "core",
    apply: (_, { command, mode, isPreview }) =>
      mode === "sample" && (command === "serve" || isPreview === true),
    configureServer: serve,
    configurePreviewServer: serve,
  };
}
