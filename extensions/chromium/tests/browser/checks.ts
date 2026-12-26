import type { Reporter, TestCase, TestResult } from "@playwright/test/reporter";

/** Prints one line for each check, as the scenario of the app does. */
export default class Checks implements Reporter {
  #done = 0;
  #passed = 0;

  onTestEnd(check: TestCase, { status, errors, annotations }: TestResult): void {
    this.#done += 1;
    if (status === "passed") this.#passed += 1;
    const results = annotations
      .filter(({ type }) => type === "result")
      .map((one) => `, ${one.description ?? ""}`)
      .join("");
    console.log(`${status === "passed" ? "pass" : "FAIL"}  ${check.title}${results}`);
    for (const { message } of errors) console.log(`      ${message ?? "no message"}`);
  }

  onError({ message }: { readonly message?: string }): void {
    console.log(`FAIL  ${message ?? "no message"}`);
  }

  onEnd(): void {
    console.log(`${String(this.#passed)} of ${String(this.#done)} checks passed`);
  }

  printsToStdio(): boolean {
    return true;
  }
}
