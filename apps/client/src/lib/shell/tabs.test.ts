import { expect, test } from "vitest";
import { activeTab, added, firstTabs, moved, placed, removed, reopened, type Tabs } from "./tabs";

const pagesOf = ({ list }: Tabs): readonly string[] => list.map(({ page, job }) => job ?? page);

test("the first tabs are the pages, and one of them shows", () => {
  const tabs = firstTabs("profile");
  expect(pagesOf(tabs)).toEqual(["today", "jobs", "find", "profile"]);
  expect(activeTab(tabs).page).toBe("profile");
});

test("a new tab stands after another one or at the end", () => {
  const tabs = added(firstTabs("jobs"), { page: "jobs", job: "a" }, { after: 1 });
  expect(pagesOf(tabs)).toEqual(["today", "jobs", "a", "find", "profile"]);
  expect(activeTab(tabs).job).toBe("a");
  const behind = added(tabs, { page: "jobs", job: "b" }, { shows: false });
  expect(pagesOf(behind).at(-1)).toBe("b");
  expect(activeTab(behind).job).toBe("a");
});

test("the neighbor of a closed tab shows, and the last tab stays", () => {
  const closed = removed(firstTabs("find"), [2]);
  expect(activeTab(closed).page).toBe("profile");
  expect(activeTab(removed(closed, [3])).page).toBe("jobs");
  expect(pagesOf(removed(closed, [0, 1, 3]))).toEqual(["profile"]);
});

test("a closed tab comes back where it was, with its job", () => {
  const tabs = placed(firstTabs("jobs"), 1, { page: "jobs", job: "a" });
  const back = reopened(removed(tabs, [1]));
  expect(pagesOf(back)).toEqual(["today", "a", "find", "profile"]);
  expect(activeTab(back).job).toBe("a");
  expect(reopened(back)).toBe(back);
});

test("a tab moves to another position", () => {
  expect(pagesOf(moved(firstTabs("today"), 0, 2))).toEqual(["jobs", "find", "today", "profile"]);
});
