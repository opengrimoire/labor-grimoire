import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { FormSites } from "./form-sites";

const LEVER = "https://jobs.lever.co";
const ASHBY = "https://jobs.ashbyhq.com";

function sitesWith(allowed: readonly string[] = []): FormSites {
  return new FormSites({
    sites: [`${LEVER}/*`, `${ASHBY}/*`],
    has: (site) => Promise.resolve(allowed.includes(site)),
  });
}

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

test("only a site of forms that the person did not allow yet is offered", async () => {
  const frames = ["https://ads.example", "https://jobs.lever.co.evil.example", LEVER, ASHBY];
  expect(await sitesWith().closed(frames)).toBe(LEVER);
  expect(await sitesWith([`${LEVER}/*`]).closed(frames)).toBe(ASHBY);
  expect(await sitesWith().closed(frames.slice(0, 2))).toBeUndefined();
});

test("a permission wakes only what waits for its site", async () => {
  const sites = sitesWith();
  const answers: string[] = [];
  const lever = sites.allowed(LEVER).then((is) => answers.push(`lever ${String(is)}`));
  const ashby = sites.allowed(ASHBY).then((is) => answers.push(`ashby ${String(is)}`));
  sites.allow([`${LEVER}/*`]);
  await lever;
  expect(answers).toEqual(["lever true"]);
  await vi.advanceTimersByTimeAsync(2 * 60 * 1000);
  await ashby;
  expect(answers).toEqual(["lever true", "ashby false"]);
  // A later permission starts nothing.
  sites.allow([`${ASHBY}/*`]);
  expect(await sites.allowed("https://ads.example")).toBe(false);
});

test("a second question about a site takes the place of the first", async () => {
  const sites = sitesWith();
  const first = sites.allowed(LEVER);
  const second = sites.allowed(LEVER);
  sites.allow([`${LEVER}/*`]);
  expect(await Promise.all([first, second])).toEqual([false, true]);
});
