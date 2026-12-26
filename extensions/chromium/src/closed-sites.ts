/** A site that forbids programs. The extension reads nothing there. */
interface ClosedSite {
  readonly name: string;
  /** The part of the host that every country of the site has. */
  readonly host: string;
}

export const CLOSED_SITES: readonly ClosedSite[] = [
  { name: "LinkedIn", host: "linkedin" },
  { name: "OCC", host: "occ.com.mx" },
  { name: "Computrabajo", host: "computrabajo" },
  { name: "Indeed", host: "indeed" },
];

/** The name of the closed site of an address, if it is one. */
export function closedSite(address: URL): string | undefined {
  // The points at both sides keep a host whole: `notindeed.com` is another site.
  const host = `.${address.hostname}.`;
  return CLOSED_SITES.find((site) => host.includes(`.${site.host}.`))?.name;
}
