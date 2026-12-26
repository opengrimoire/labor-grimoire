import { expect, it } from "vitest";
import VIEW from "../../../../../fixtures/boundary/extension-view.json";
import { extensionView } from "./extension";

it("the interface and the core agree on the shape of the extension", () => {
  expect(extensionView(VIEW, "extension")).toEqual(VIEW);
});
