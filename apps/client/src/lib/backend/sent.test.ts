import { expect, it } from "vitest";
import SENT from "../../../../../fixtures/boundary/sent-view.json";
import { sentView } from "./sent";

it("the interface and the core agree on the shape of what was sent", () => {
  expect(sentView(SENT, "sent")).toEqual(SENT);
});
