# Test people and jobs

Everything in this folder is invented, except the schema of a standard: people, companies, contact details and jobs. Email addresses use `example.com`, `example.org` or `example.net`, and phone numbers use the reserved range `555 01xx`. Never add a real CV or a real posting.

- `people/<person>.json`: a profile with true facts.
- `jobs/<person>-<number>.txt`: the text of a job, as a person would paste it.
- `labels/<person>-<number>.json`: what a careful reader found in that job for that person.
- `questions/<language>.json`: questions of application forms, each with its kind and scope.
- `forms/`: application pages made by hand for the tests of the extension. `ashby.html`, `greenhouse.html`, `lever.html` and `workable.html` follow the structure of those systems, `frame.html` shows a form in a frame of another origin, and `controlled.js` has the fields that a script of the page controls. They count each submit, and no test may cause one.
- `boundary/`: a profile, a job, a list of jobs and lists of changes in every shape that the core and the interface send to each other. The tests of both sides read them.
- `schemas/json-resume.json`: the schema of JSON Resume, version 1.11.0 of the package `@jsonresume/schema`, under the MIT license in `json-resume-license.md`. The export of a profile has to be valid for it.
- `held/`: jobs, labels and questions that no method was built with. Use them only for a final measure. Do not read them to improve a method.

## A person

```json
{
  "id": "short-name",
  "person": {
    "name": "", "email": "", "phone": "", "place": "City, State", "country": "MX",
    "links": [{ "label": "LinkedIn", "url": "https://example.com/..." }]
  },
  "languages": ["es", "en"],
  "introductions": [{ "id": "i1", "direction": "front desk", "words": { "es": "", "en": "" } }],
  "entries": [
    {
      "id": "e1",
      "kind": "job | study | project | course | volunteer",
      "organization": "Hotel Sol",
      "role": { "es": "Recepcionista", "en": "Receptionist" },
      "place": "Guadalajara, Jalisco",
      "start": "2022-03",
      "end": "2025-08 | 2025 | current | null when unknown",
      "facts": [{ "id": "f1", "words": { "es": "", "en": "" }, "starred": true }]
    }
  ],
  "facts": [
    { "id": "s1", "kind": "skill", "words": { "es": "Facturación electrónica (CFDI)", "en": "Electronic invoicing (CFDI)" } },
    { "id": "l1", "kind": "language", "language": "en", "level": "A1 | A2 | B1 | B2 | C1 | C2 | native", "words": { "es": "Inglés intermedio", "en": "Intermediate English" } },
    { "id": "c1", "kind": "certificate", "organization": "", "date": "2024-05", "words": {} },
    { "id": "k1", "kind": "license", "words": { "es": "Licencia de conducir tipo B" } }
  ]
}
```

A `words` object has `es`, `en`, or both. A date is `YYYY`, `YYYY-MM` or `YYYY-MM-DD`. A fact without `starred` has no star. One fact is one statement or one skill.

## A label

```json
{
  "job": "short-name-1",
  "person": "short-name",
  "posting": {
    "title": "", "company": null, "place": null, "salary": null, "contract": null,
    "language": "es | en", "signs": ["age", "gender", "marital_status", "appearance", "health", "scam_fee", "scam_documents", "scam_pay", "scam_contact"]
  },
  "requirements": [
    { "quote": "exact words of the job", "kind": "condition | skill", "weight": "required | wanted", "state": "shown | unclear | missing", "facts": ["f1"] }
  ],
  "facts": { "must": ["f1"], "may": ["f2"], "not": ["f3"] }
}
```

Rules for the person who labels:

1. A requirement is something that the employer asks from the candidate: something to have, to know, to be able to do, or to accept. The duties of the job count only when they name a clear skill, tool or task that a CV can answer. Benefits, praise of the company and legal text are not requirements.
2. `quote` is copied letter by letter from the job, without a line break inside, and is the shortest part that says it completely. Each separate thing is its own requirement: "Excel, SAP and good English" has three.
3. `condition` is permission to work, place, travel, schedule, language level, license, degree, age, gender, or a number of years. All the rest is `skill`.
4. `weight` is `wanted` when the job says that it is an advantage, desirable or a plus. Otherwise it is `required`.
5. `state` is `shown` when facts of the person answer it, `missing` when nothing does, and `unclear` when a fact answers a part of it or something close.
6. Each fact of the person is in exactly one list. Think of a CV of one page for this job, with at most 14 facts of entries and 12 of the rest. `must` is a fact whose absence would hurt this application. `not` is a fact that takes space without helping. `may` is all the rest. `must` is never larger than the page.
7. `signs` lists only what the text really has.

## How a method is measured

These rules were written before any method existed.

- **A requirement is found** when a method marks a part of the text whose words overlap with the labeled words, with an intersection over union of at least 0.3. Each mark can find one label, and each label counts once. The pairs with the largest overlap go first. A mark without a pair is wrong.
- **Facts** use the same page for every method: at most 14 facts of entries and 12 of the rest. The result is the part of all `must` facts that the method chose. The baseline takes the newest entries first and the rest in the order of the profile, without reading the job.
- **An imported entry is right** when its organization, role, start and end are all the same after the removal of accents, case and spaces at the ends. A **word is placed** when it is in some part of the imported draft, and every other word must be in "Not placed".
