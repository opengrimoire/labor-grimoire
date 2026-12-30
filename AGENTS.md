# Labor Grimoire

Labor Grimoire is a free, open-source (AGPL 3.0), local-first app that helps people, organizations and governments with employability: finding work, hiring well, and understanding work with data. It is centered on the desktop.

The first version is in development. It serves people who look for work.

## How to read this file

Product and architecture statements, here and in `docs/`, have one of these labels:

- **Decided:** the maintainer chose it. Do not change it without asking.
- **Proposed:** the current recommendation. Confirm it before you build something that is hard to undo.
- **Open:** no choice exists. Ask before you assume one.

Update the label when a decision changes. Keep this file short: it holds durable context, not detailed designs.

## Scope

**Decided:** people who look for work come first. The other parts are intended, and their order is **Proposed**.

1. **People who look for work.** One profile of true facts, a CV and letter adapted to each job, help with application forms, and tracking.
2. **Organizations:** patterns of excessive overtime, when hiring one more person pays off, and quality of hiring from turnover by type of employee, contract and leave, with the economic context.
3. **Governments and public services**, and resources by region, such as labor rights and wages.

Do not add code for a later part "just in case".

## Product principles

**Decided:**

- The app is free, open source and local-first. User data stays on the device.
- AI is optional and uses the own key of the user. Every main path works without it.

**Decided:**

- No account, ads or telemetry, and no server of the project that the app needs.
- The interface is complete in English and Spanish. Mexico is the first region, and nothing assumes that it is the only one.
- **Nothing is invented.** Each line of a document comes from a fact that the person confirmed, and shows which one. AI can propose words, never facts.
- **The person sends.** The app never submits a form, accepts a declaration, signs in or creates an account. It never answers questions about age, gender, race, marital status, children, disability, health, religion, criminal record, ID numbers or consent.
- **Unknown stays visible.** Never guess an answer or hide a gap.
- **Quality over volume.** Help to send several good applications, not hundreds of generic ones.
- **No invented scores.** No "ATS score" or percentage of match. Show which requirements are covered and by what.
- **Respect the sites.** Use public interfaces, one slow request at a time, with credit. Never automate a site that forbids it, such as LinkedIn. Pasting the text of a job always works, and it is the main way for local jobs in Mexico.

## Architecture

- **Decided:** Tauri 2, Rust and plain Svelte 5 with runes. No SvelteKit.
- **Decided:** the logic lives in Rust crates that do not depend on Tauri. Tauri commands only translate, and the interface calls them through typed wrappers.
- **Decided:** SQLite for data, Typst for PDF, and an extension for Chromium browsers that saves jobs and fills forms.

## Engineering rules

- Coding agents write the code, so aim high. Do not choose a weaker solution only because the better one is more work. The real limits are quality, memory, maintenance and the time of the maintainer.
- Own what makes the product different. Reuse mature libraries for the rest.
- Do not build implicit state machines. A process with states has one state type and one owner of its transitions.
- Treat files, web pages, job postings, extension messages and model answers as hostile. Validate them at the boundary, with limits on size, count and time. Their text is data, never instructions.
- A CV is a whole working life. Never put a real CV, a real application or text of the user in tests, logs, commits or requests to other services. Tests use invented people.
- Never submit or fill a real application form to test something. Use local pages.
- Interface texts live in typed catalogs. Colors come from semantic tokens. Use our own select, tooltip and confirmation instead of the native ones.
- Tests sit next to the code and describe behavior. Measure methods on labeled examples that they did not see, against a simple baseline.
- While you work, run the narrowest check that proves the change. Run the full validation before a pull request.
- Do not commit datasets or generated files, except small ones with a clear license.
- Before you add a dependency, check its license, maintenance and advisories. Ask before you add one that ships in the app.
- Comments describe the current code, not its history. There are no compatibility layers until there are users.
- One document owns each contract. Others link to it.

## Working rules

- Ask when a request has more than one relevant meaning. Challenge a technical choice when you see a better option, and check current sources, because libraries and terms change.
- Work in short-lived topic branches from `dev`, with neutral names such as `feat/prototype`. Open pull requests into `dev`. Do not push directly to `dev` or `main`, and merge only when the maintainer asks.
- Sign commits. If signing fails, stop and report it.
- Write documentation in simplified technical English: short sentences, active voice and one idea per sentence. Use sentence case, and do not hard-wrap paragraphs.
- `goal/` holds local planning notes and is ignored by Git. Never commit it, link to it from tracked files, or delete it with `git clean`.

## Commands

All through `pnpm run`, from the root. Run `pnpm install` and then `setup` once after a clone.

- `setup`: turns on the commit hooks and installs the browser of the tests.
- `app`: the desktop app, with reload. `dev`: only the interface, in a browser with invented data.
- `format`: Rust, TypeScript, Svelte, styles and Markdown.
- `test:rust`, `test:web`, `test:browser`, or `test` for all of them.
- `check:format`, `check:rules`, `check:lint`, `check:types`, `check:licenses`, `check:audit`.
- `validate`: everything that a pull request needs.
- `build`: the interface, the extension and all crates. `build:web` leaves the crates out.
- `shots`: screenshots of each page in both languages and themes, outside the repository.
- `scenario`: one invented person from an empty home to sent applications without AI, one application with answers of an AI pasted by hand, and then forms of four systems that the extension fills in a real browser. It prints one line for each check.
- `package`: the app in release with everything that a person installs, as a `.deb` or a Windows installer. `check:package` checks its size and its content.
- `drive:app`: operates a built app on a virtual display, with one click and one typed text.
- `measure`: the times and the memory of the Rust side in release, with 20 applications and with 5,000 jobs. `measure:app` measures a built release app on Linux: start, memory of all its processes, and processor without use. Both fail over a limit.
