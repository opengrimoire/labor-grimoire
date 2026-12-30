import { expect, test } from "vitest";
import cases from "../../../../fixtures/boundary/job-data.json" with { type: "json" };
import { readPosting } from "./posting";
import { plainText } from "./text";

const JOB = {
  "@context": "https://schema.org",
  "@type": "JobPosting",
  title: "Head baker",
  hiringOrganization: { "@type": "Organization", name: "Roble Bakery" },
  description: "<p>Bakes bread.</p>",
};

const read = (data: unknown, language = "en"): ReturnType<typeof readPosting> =>
  readPosting([JSON.stringify(data)], language);

test("a page writes its data in several shapes", () => {
  const expected = { title: "Head baker", company: "Roble Bakery", description: "<p>Bakes bread.</p>" };
  const breadcrumb = { "@type": "BreadcrumbList", name: "Jobs" };
  for (const data of [
    JOB,
    [breadcrumb, JOB],
    { "@graph": [breadcrumb, JOB] },
    { ...JOB, "@type": ["JobPosting", "Thing"] },
    { ...JOB, hiringOrganization: "Roble Bakery" },
    { ...JOB, hiringOrganization: [{ name: " Roble\n Bakery " }] },
    [JOB, JOB],
  ]) {
    expect(read(data)).toMatchObject(expected);
  }
});

test("the codes become words in the language of the page", () => {
  const data = {
    ...JOB,
    jobLocation: [
      { address: { addressLocality: "Puebla", addressRegion: "Puebla", addressCountry: "MX" } },
      { address: { addressLocality: "Toluca", addressCountry: { name: "MX" } } },
    ],
    jobLocationType: "TELECOMMUTE",
    baseSalary: { currency: "MXN", value: { minValue: "18000", maxValue: 22000, unitText: "MONTH" } },
    employmentType: ["FULL_TIME", "TEMPORARY"],
    datePosted: "2026-03-02T23:30:00-06:00",
  };
  expect(read(data)).toMatchObject({
    place: "Remote; Puebla, Mexico; Toluca, Mexico",
    salary: "18,000 - 22,000 MXN / month",
    contract: "Full time, Temporary",
    posted: "2026-03-02",
  });
  expect(read(data, "es-MX")).toMatchObject({
    place: "Remoto; Puebla, México; Toluca, México",
    contract: "Tiempo completo, Temporal",
  });
});

test("what the data does not say stays unknown", () => {
  const unknown = { place: "", salary: "", contract: "", posted: "" };
  expect(read(JOB)).toMatchObject(unknown);
  const strange = {
    ...JOB,
    jobLocation: { address: 4 },
    baseSalary: { currency: "MXN", value: { minValue: 0, maxValue: 0, unitText: "MONTH" } },
    employmentType: "OTHER",
    datePosted: "2026-02-31",
  };
  expect(read(strange)).toMatchObject(unknown);
  expect(read({ ...JOB, title: "a".repeat(301), hiringOrganization: { name: ["x"] } })).toMatchObject({
    title: "",
    company: "",
  });
});

test("a page with several jobs, or with damaged data, has no job in its data", () => {
  expect(read([JOB, { ...JOB, title: "Night baker" }])).toBeUndefined();
  expect(read({ "@type": "Organization" })).toBeUndefined();
  expect(readPosting(["{ not json", "", "null", "4"], "en")).toBeUndefined();
  expect(readPosting(["{ not json", JSON.stringify(JOB)], "en")).toMatchObject({ title: "Head baker" });
});

test("data that is too big or too deep does not stop the page", () => {
  expect(read({ ...JOB, description: "a".repeat(600_000) })).toBeUndefined();
  const deep = `${"[".repeat(5_000)}${JSON.stringify(JOB)}${"]".repeat(5_000)}`;
  expect(readPosting([deep], "en")).toBeUndefined();
});

test("a description becomes text with its lines, and nothing of it runs", () => {
  const html =
    "<h2>Requirements</h2><ul><li>Bakes <b>bread</b></li><li>Is on time</li></ul><p>Come&nbsp;in.</p>";
  const text = "Requirements\n\n- Bakes bread\n- Is on time\n\nCome in.";
  expect(plainText(html)).toBe(text);
  // Some pages write the signs of the description twice.
  expect(plainText(html.replaceAll("&", "&amp;").replaceAll("<", "&lt;"))).toBe(text);
  expect(plainText('<script>run(1)</script><style>p{}</style><p onclick="x()">Pays 5 &lt; 6</p>')).toBe(
    "Pays 5 < 6",
  );
  expect(plainText("Bakes bread.<br>Is on time.")).toBe("Bakes bread.\nIs on time.");
});

test("the extension reads the same as the app", () => {
  for (const { name, language, scripts, posting } of cases) {
    const found = readPosting(
      scripts.map((script) => JSON.stringify(script)),
      language,
    );
    if (found === undefined) {
      expect(posting, name).toBeNull();
    } else {
      const { description, ...fields } = found;
      expect({ ...fields, text: description }, name).toEqual(posting);
    }
  }
});
