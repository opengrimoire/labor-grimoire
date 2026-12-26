import { profile } from "$lib/profile/store.svelte";
import { companyStore } from "./companies.svelte";
import { RemoteStore } from "./remote.svelte";

/** The country where the person lives, when the profile has it. */
function home(): string | null {
  return profile.view?.dossier.profile.person.country || null;
}

/** The stores of this window. */
export const companies = companyStore(home);
export const remote = new RemoteStore(home);

/** The part of the page that shows. It stays while the person looks at another page. */
export const part = $state<{ shown: "companies" | "remote" }>({ shown: "companies" });
