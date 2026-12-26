/** A site that forbids programs. The extension reads nothing there. */
interface ClosedSite {
  readonly name: string;
  /** Parts of a host that only this site has, in every country. */
  readonly hosts: readonly string[];
}

export const CLOSED_SITES: readonly ClosedSite[] = [
  { name: "LinkedIn", hosts: ["linkedin", "lnkd.in"] },
  { name: "OCC", hosts: ["occ.com.mx"] },
  { name: "Computrabajo", hosts: ["computrabajo"] },
  { name: "Indeed", hosts: ["indeed"] },
];

/** The name of the closed site of an address, if it is one. */
export function closedSite(address: URL): string | undefined {
  // The points at both sides keep a host whole: `notindeed.com` is another site.
  const host = `.${address.hostname}.`;
  return CLOSED_SITES.find((site) => site.hosts.some((part) => host.includes(`.${part}.`)))?.name;
}
