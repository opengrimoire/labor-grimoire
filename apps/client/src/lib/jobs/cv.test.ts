import { expect, test } from "vitest";
import type { Backend, CvView, JobView } from "$lib/backend";
import { CvStore, type CvSource } from "./cv.svelte";

const source = (id: string): CvSource => ({
  // The store reads only the name of the job.
  job: { id } as unknown as JobView,
  profile: undefined,
  design: "sans",
});

test("the settled CV has the change that came while another one was made", async () => {
  const answers: PromiseWithResolvers<CvView>[] = [];
  const cv = new CvStore();
  const ask = (): Promise<CvView> => {
    const answer = Promise.withResolvers<CvView>();
    answers.push(answer);
    return answer.promise;
  };
  cv.start({ cv: ask } as unknown as Backend);
  const [first, second] = [{ length: "one" }, { length: "two" }] as unknown as [CvView, CvView];
  void cv.show(source("j1"));
  void cv.show(source("j1"));
  const settled = cv.settled("j1");
  const other = cv.settled("j2");
  await expect.poll(() => answers.length).toBe(1);
  answers[0]?.resolve(first);
  await expect.poll(() => answers.length).toBe(2);
  answers[1]?.resolve(second);
  expect(await settled).toBe(second);
  expect(await other).toBeUndefined();
});
