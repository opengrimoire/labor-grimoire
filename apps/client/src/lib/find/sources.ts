import type { LinkProblem } from "$lib/backend";
import type { Texts } from "$lib/texts/en";
import type { SaveProblem } from "./saving.svelte";

/** The open board of remote jobs. Its rules ask for a link that people see. */
export const REMOTE_SOURCE = { name: "Himalayas", address: "https://himalayas.app" };

/** The registry with the names of the companies. `crates/lg-sources/data/NOTICE.md` has its whole notice. */
export const COMPANY_SOURCE = {
  name: "career-ops",
  address: "https://github.com/career-ops-hq/career-ops",
  license: "CC BY 4.0",
  licenseAddress: "https://creativecommons.org/licenses/by/4.0/",
};

/** What the page says when a site did not give the job that the person wanted. */
export function problemText(t: Texts["find"], problem: SaveProblem | LinkProblem): string {
  return problem.why === "forbidden" ? t.forbidden(problem.site) : t.ends[problem.why];
}

/** What the page says when a search gave no answer. The other reasons speak about one job. */
export function searchProblemText(
  t: Texts["find"],
  { why }: LinkProblem | { readonly why: "failed" },
): string {
  if (why === "failed") return t.search.failed;
  return why === "busy" || why === "unreachable" ? t.ends[why] : t.search.refused;
}
