import AGPL from "../../../../../LICENSE?raw";
import UNICODE from "../../../../../crates/lg-core/LICENSE-UNICODE?raw";
import SANS from "../../../../../crates/lg-document/fonts/SourceSans3-OFL.txt?raw";
import SERIF from "../../../../../crates/lg-document/fonts/SourceSerif4-OFL.txt?raw";
import COMPANIES from "../../../../../crates/lg-sources/data/NOTICE.md?raw";
import type { ShippedPackage } from "./licenses";
import licenses from "virtual:licenses";

/** Something that the app ships, with the notices that must stay with it. */
export interface Credit {
  readonly name: string;
  readonly license: string;
  /** Page of its source. */
  readonly address: string | null;
  readonly texts: readonly string[];
}

/** The app itself, and the data and fonts that are not packages. `docs/credits.md` has the same list. */
const OWN: readonly Credit[] = [
  { name: "Labor Grimoire", license: "AGPL-3.0", address: null, texts: [AGPL] },
  { name: "Unicode CLDR 48", license: "Unicode-3.0", address: "https://cldr.unicode.org", texts: [UNICODE] },
  {
    name: "career-ops",
    license: "CC-BY-4.0",
    address: "https://github.com/career-ops-hq/career-ops",
    texts: [COMPANIES],
  },
  {
    name: "Source Sans 3",
    license: "OFL-1.1",
    address: "https://github.com/adobe-fonts/source-sans",
    texts: [SANS],
  },
  {
    name: "Source Serif 4",
    license: "OFL-1.1",
    address: "https://github.com/adobe-fonts/source-serif",
    texts: [SERIF],
  },
];

function ofPackage({ name, version, license, address, texts }: ShippedPackage): Credit {
  return {
    name: `${name} ${version}`,
    license,
    // Some packages have an address that a browser does not open.
    address: address?.startsWith("https://") ? address : null,
    texts: texts.flatMap((at) => licenses.texts[at] ?? []),
  };
}

/** Everything that the app ships. It is large, so the page loads this file only to show it. */
export const CREDITS: readonly Credit[] = [...OWN, ...licenses.packages.map(ofPackage)];
