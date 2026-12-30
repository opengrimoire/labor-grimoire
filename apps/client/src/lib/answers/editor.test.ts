import { describe, expect, it } from "vitest";
import view from "../../../../../fixtures/boundary/sheet-view.json";
import { sheetView, type FormQuestion } from "$lib/backend/forms";
import { amountText, centsOf, currenciesFor, editorOf, isSameAnswer, payOf, salaryOf } from "./editor";

const question = (changes: Partial<FormQuestion>): FormQuestion => ({
  section: "",
  label: "",
  description: "",
  options: [],
  input: "text",
  is_required: true,
  is_cut: false,
  ...changes,
});

describe("the editor of a question", () => {
  it("follows the names of the kinds that the core uses", () => {
    const editors = new Map(
      sheetView(view, "sheet").fields.map(({ asks, question: asked }) => {
        const kind = asks.is === "known" ? asks.kind : "";
        return [kind, editorOf(asked, kind)] as const;
      }),
    );
    expect(editors.get("expected_salary")).toBe("salary");
    expect(editors.get("start_date")).toBe("start");
    expect(editors.get("workplace")).toBe("options");
    expect(editors.get("email")).toBe("line");
  });

  it("is the one of the page when the page has options", () => {
    const ranges = { options: ["Less than 10,000", "More than 10,000"] };
    expect(editorOf(question({ ...ranges, input: "choice" }), "expected_salary")).toBe("options");
    expect(editorOf(question({ ...ranges, input: "choices" }), "workplace")).toBe("several");
    expect(editorOf(question({ input: "date" }), "start_date")).toBe("day");
    expect(editorOf(question({ input: "file" }), "cv_file")).toBeUndefined();
  });
});

describe("an amount", () => {
  it("is read as a person in Mexico or the United States writes it", () => {
    expect(centsOf("14000")).toBe(1_400_000);
    expect(centsOf("$14,000")).toBe(1_400_000);
    expect(centsOf(" 1,250,000.5 ")).toBe(125_000_050);
    expect(centsOf("17.50")).toBe(1750);
  });

  it("is never guessed", () => {
    for (const text of ["", "0", "17,50", "14.000", "14k", "10,000-12,000", "-5", "99999999999"]) {
      expect(centsOf(text), text).toBeUndefined();
    }
  });

  it("comes back as it was", () => {
    expect(amountText(1_400_000)).toBe("14,000");
    expect(amountText(1750)).toBe("17.50");
  });
});

describe("a salary", () => {
  it("needs all its parts, and the app does not suppose the taxes", () => {
    const pay = { ...payOf(null, "MX"), amount: "14,000" };
    expect(pay).toMatchObject({ currency: "MXN", period: "month", basis: "" });
    expect(salaryOf(pay)).toBeUndefined();
    const whole = salaryOf({ ...pay, basis: "net" });
    expect(whole).toEqual({ is: "salary", cents: 1_400_000, currency: "MXN", period: "month", basis: "net" });
    expect(whole && salaryOf(payOf(whole, null))).toEqual(whole);
  });

  it("offers the currencies in use, first the usual ones, and keeps a saved one that ended", () => {
    const offered = currenciesFor("");
    expect(offered.slice(0, 2)).toEqual(["MXN", "USD"]);
    expect(offered).not.toContain("ATS");
    expect(new Set(offered).size).toBe(offered.length);
    const known = new Set(Intl.supportedValuesOf("currency"));
    expect(offered.filter((code) => !known.has(code) && !["XCG", "ZWG"].includes(code))).toEqual([]);
    expect(currenciesFor("ATS")).toContain("ATS");
  });

  it("is the same in any order of its parts", () => {
    const one = { is: "notice", days: 7 } as const;
    expect(isSameAnswer({ days: 7, is: "notice" }, one)).toBe(true);
    expect(isSameAnswer({ is: "notice", days: 14 }, one)).toBe(false);
    expect(isSameAnswer(null, one)).toBe(false);
  });
});
