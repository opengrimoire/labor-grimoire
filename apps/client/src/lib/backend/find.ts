import type { Language } from "./profile";
import { array, boolean, integer, nullable, object, oneOf, string, text, type Infer } from "./schema";

/** Why the last question to a site gave no jobs. They match `Trouble` in `crates/lg-core/src/opening.rs`. */
export const SITE_TROUBLES = ["unreachable", "busy", "gone", "unreadable"] as const;
export type SiteTrouble = (typeof SITE_TROUBLES)[number];

const day = text(/^\d{4}-\d{2}-\d{2}$/u, "a day");
const moment = text(/^\d{4}-\d{2}-\d{2}T[\d:.]+Z$/u, "a moment");

const company = { board: string, name: string, system: string, address: string };

/** Reads a list of `CompanyOffer` in `crates/lg-app/src/company.rs`. */
export const companyOffers = array(object({ ...company, is_followed: boolean, is_local: boolean }));

/** Reads `LocalCompanies` in `crates/lg-app/src/company.rs`. */
export const localCompanies = object({ seen: day, count: integer, companies: companyOffers });

/** Reads `FindView` in `crates/lg-app/src/find.rs`. */
export const findView = object({
  companies: array(
    object({
      ...company,
      checked: nullable(moment),
      trouble: nullable(oneOf(...SITE_TROUBLES)),
      waits: nullable(moment),
      jobs: integer,
      new: integer,
    }),
  ),
  openings: array(
    object({
      board: string,
      id: string,
      company: string,
      title: string,
      place: string,
      countries: array(string),
      is_remote: boolean,
      posted: nullable(day),
      found: day,
      closes: nullable(day),
      address: string,
      is_new: boolean,
      is_missing: boolean,
      job: nullable(string),
    }),
  ),
  count: integer,
  unknown: integer,
  countries: array(string),
});

export type CompanyOffer = Infer<typeof companyOffers>[number];
export type LocalCompanies = Infer<typeof localCompanies>;
export type FindView = Infer<typeof findView>;
export type CompanyRow = FindView["companies"][number];
export type OpeningRow = FindView["openings"][number];

/** Which jobs the person wants to see. It matches `JobFilter` in `crates/lg-app/src/find.rs`. */
export interface JobFilter {
  readonly words: string;
  /** The code of a country. */
  readonly country: string | null;
  /** The jobs that name no country are there too. */
  readonly with_unknown: boolean;
  readonly is_remote: boolean;
  /** Leaves out the jobs whose name is surely in another language. */
  readonly language: Language | null;
  /** The board of one company. */
  readonly board: string | null;
  /** How many jobs come at most. */
  readonly most: number;
}

/** Reads `RemoteView` in `crates/lg-app/src/remote.rs`. */
export const remoteView = object({
  jobs: array(
    object({
      title: string,
      company: string,
      salary: string,
      countries: array(string),
      others: integer,
      posted: nullable(day),
      address: string,
      job: nullable(string),
    }),
  ),
  is_last: boolean,
});

export type RemoteView = Infer<typeof remoteView>;
/** A remote job. Without `countries` and `others`, it is open to every country. */
export type RemoteRow = RemoteView["jobs"][number];

/** What the person looks for in the open board. It matches `RemoteSearch` in `crates/lg-app/src/remote.rs`. */
export interface RemoteSearch {
  readonly words: string;
  /** The code of the country from where the person would work. */
  readonly country: string | null;
  /** Which part of the answer, from 1. */
  readonly page: number;
}
