import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { FormSites } from "./form-sites";

const LEVER = "https://jobs.lever.co";
const ASHBY = "https://jobs.ashbyhq.com";

function sitesWith(allowed: readonly string[] = [], stayAwake = vi.fn()): FormSites {
  return new FormSites({
    sites: [`${LEVER}/*`, `${ASHBY}/*`],
    has: (site) => Promise.resolve(allowed.includes(site)),
    stayAwake,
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

test("the worker stays awake while the person decides, and not after it", async () => {
  const stayAwake = vi.fn();
  const sites = sitesWith([], stayAwake);
  const lever = sites.allowed(LEVER);
  await vi.advanceTimersByTimeAsync(65 * 1000);
  expect(stayAwake).toHaveBeenCalledTimes(3);
  sites.allow([`${LEVER}/*`]);
  expect(await lever).toBe(true);
  const ashby = sites.allowed(ASHBY);
  await vi.advanceTimersByTimeAsync(10 * 60 * 1000);
  expect(await ashby).toBe(false);
  expect(stayAwake.mock.calls.length).toBeLessThanOrEqual(3 + 6);
});

test("a second question about a site takes the place of the first", async () => {
  const sites = sitesWith();
  const first = sites.allowed(LEVER);
  const second = sites.allowed(LEVER);
  sites.allow([`${LEVER}/*`]);
  expect(await Promise.all([first, second])).toEqual([false, true]);
});
