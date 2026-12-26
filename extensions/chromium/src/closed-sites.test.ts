import { expect, test } from "vitest";
import cases from "../../../fixtures/boundary/closed-sites.json" with { type: "json" };
import { closedSite } from "./closed-sites";

test("the extension knows the sites that forbid programs, in every country", () => {
  const closed = {
    "https://www.linkedin.com/jobs/view/1": "LinkedIn",
    "https://mx.linkedin.com/jobs": "LinkedIn",
    "https://www.occ.com.mx/empleo/oferta/1": "OCC",
    "https://mx.computrabajo.com/ofertas": "Computrabajo",
    "https://www.computrabajo.com.mx/": "Computrabajo",
    "https://mx.indeed.com/viewjob?jk=1": "Indeed",
    "https://INDEED.com./viewjob": "Indeed",
    "https://www.indeed.co.uk/viewjob": "Indeed",
  };
  for (const [address, name] of Object.entries(closed)) {
    expect(closedSite(new URL(address)), address).toBe(name);
  }
});

test("a site with a similar name or address is open", () => {
  for (const address of [
    "https://notindeed.com/",
    "https://indeed-jobs.example/",
    "https://jobs.example/?from=linkedin.com",
    "https://jobs.example/www.linkedin.com/",
    "https://occ.example/com.mx",
  ]) {
    expect(closedSite(new URL(address)), address).toBeUndefined();
  }
});

test("the extension closes the same sites as the app", () => {
  for (const { host, site } of cases) {
    expect(closedSite(new URL(`https://${host}/`)) ?? null, host).toBe(site);
  }
});
