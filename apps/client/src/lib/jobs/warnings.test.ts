import { describe, expect, it } from "vitest";
import { LIMIT_SIGNS, REGIONS, SCAM_SIGNS } from "$lib/backend/job";
import { en } from "$lib/texts/en";
import { es } from "$lib/texts/es";
import { reasonOf } from "./warnings";

describe("reasonOf", () => {
  it("cites a law only for a limit in a known region", () => {
    for (const { warnings } of [en.jobs, es.jobs]) {
      for (const sign of LIMIT_SIGNS) {
        expect(reasonOf(warnings, sign, null)).toBe(warnings.limit);
        for (const region of REGIONS) expect(reasonOf(warnings, sign, region)).toMatch(/133/u);
      }
      for (const sign of SCAM_SIGNS) {
        expect(reasonOf(warnings, sign, "mexico")).toBe(reasonOf(warnings, sign, null));
      }
    }
  });
});
