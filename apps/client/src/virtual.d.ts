/** `vite.licenses.ts` makes this module. */
declare module "virtual:licenses" {
  import type { Licenses } from "$lib/settings/licenses";
  const licenses: Licenses;
  export default licenses;
}
