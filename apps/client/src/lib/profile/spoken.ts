import TABLE from "../../../../../crates/lg-core/src/spoken.json";

/** A language that a person can speak. */
export interface Spoken {
  /** Its code of ISO 639. */
  readonly code: string;
  readonly es: string;
  readonly en: string;
}

/**
 * Languages that the person can add, with their names for the documents. The browser engines do not know all of them,
 * so the core has the table. A file can bring other codes.
 */
export const SPOKEN: readonly Spoken[] = TABLE;
