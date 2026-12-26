import { test as base } from "@playwright/test";
import { Desk } from "./desk.ts";

/** One computer for all the tests of a worker. Each test has to leave nothing that went out. */
export const test = base.extend<{ desk: Desk }, { computer: Desk }>({
  computer: [
    async ({ channel }, use) => {
      const computer = await Desk.open(channel);
      await use(computer);
      await computer.close();
    },
    { scope: "worker", timeout: 600_000 },
  ],
  desk: async ({ computer }, use) => {
    computer.outside.length = 0;
    computer.sent.length = 0;
    await use(computer);
    test.expect(computer.outside).toEqual([]);
    test.expect(computer.sent).toEqual([]);
  },
});

export const { expect } = test;
