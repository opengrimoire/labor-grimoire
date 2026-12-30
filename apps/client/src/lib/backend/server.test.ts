import { expect, it } from "vitest";
import SERVER from "../../../../../fixtures/boundary/server.json";
import { CoreError, readError } from "./errors";
import { SERVER_PROBLEMS, serverStep, serverView, type NewServer } from "./server";

/** The tests of the core read the same server. */
const NEW: NewServer = { dialect: "compatible", address: "http://localhost:11434", key: "" };

it("the interface and the core agree on the shape of a server", () => {
  expect(NEW).toEqual(SERVER.new);
  expect(SERVER.views.map((view) => serverView(view, "view"))).toEqual(SERVER.views);
  expect(serverStep(SERVER.step, "step")).toEqual(SERVER.step);
});

it("the interface knows every reason why a server does not help", () => {
  for (const problem of SERVER.problems) {
    const error = readError(problem);
    expect(error).toBeInstanceOf(CoreError);
    expect(error).toMatchObject({ problem });
  }
  const whys = SERVER.problems.map(({ detail }) => detail.why);
  expect(whys).toEqual([...SERVER_PROBLEMS, "refused"]);
});
