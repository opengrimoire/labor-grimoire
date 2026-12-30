# Sources of jobs

The app gets jobs from five places, in this order of value: text that the person pastes, a link, a page that the person saves with the extension, companies that the person follows, and one open board. Each source below has its rules and its credit. The code is in `crates/lg-sources`, the only part of the app that asks a site.

## Rules for every request

`crates/lg-sources/src/net` keeps these rules, and nothing else in the app can open a connection to a site. `pnpm run check:rules` refuses network code in any other place.

- The app asks a site only for something that the person did: a link that they pasted, a company that they follow, or a search.
- It makes one request at a time to an address of a service, and waits at least one second between two of them. At Recruitee and Personio each company has its own address, and all of them share this wait.
- When a site asks to wait, the app waits as long as the site says, up to 7 days. Without a time it waits 1, 5 and then 30 minutes. It never tries again by itself inside one request.
- It keeps the mark of the last answer (`ETag`), so a list that did not change is not sent again.
- It says that it is a program, with a general name. It sends no cookies, no account and nothing about the person. A search sends its words and its country.
- It reads only `https` and public addresses. It checks each step again when a site sends it to another address.
- An answer has limits of time and size. What it says is data: the app reduces it to text and never runs it.
- When a site refuses, the app asks the person to paste the text. It never tries to pass a block, a captcha or a login.

## Sites that the app never asks

LinkedIn, OCC, Computrabajo and Indeed. The app does not make requests there, not even when another site leads to them. The person can always paste the text of a job, or save the page that they have open with the extension, except on these sites. `CLOSED_SITES` in `net/address.rs` has the list, and `fixtures/boundary/closed-sites.json` keeps it equal in the app and the extension.

## Companies in seven form systems

Each system gives the open jobs of a company to programs, without a key. The app uses the same addresses for a followed company and for the link of one job. Their pages were read on 2026-12-26.

| System          | Documentation                                                                      | What it says, and what follows                                                                                                         |
| --------------- | ---------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------- |
| Greenhouse      | [Job board API](https://docs.greenhouse.io/job-board.html)                         | Only sending an application needs a key. It may limit the requests, without a number.                                                  |
| Lever           | [Postings API](https://github.com/lever/postings-api)                              | All published jobs are public, and others may read them.                                                                               |
| Ashby           | [Job postings API](https://developers.ashbyhq.com/docs/public-job-posting-api)     | It is for the job pages of the company. No limit is published. A job that is not listed (`isListed`) is not shown.                     |
| SmartRecruiters | [Posting API](https://developers.smartrecruiters.com/docs/posting-api)             | It gives jobs that are public already. The general limit is 10 requests per second. It answers without a key, but no page promises it. |
| Workable        | [Public endpoints](https://help.workable.com/hc/en-us/articles/115012771647)       | The documented address is public, and leads to the one that the app reads.                                                             |
| Recruitee       | [Careers site API](https://docs.recruitee.com/reference/authentication-1)          | **From 10 February 2027 it needs a token of the company.** See below.                                                                  |
| Personio        | [Open positions](https://developer.personio.de/docs/integration-of-open-positions) | The XML list is for other sites that show the jobs. No limit is published.                                                             |

These systems ask for no credit. The page "Find" still shows the name of the system of each job, with a link to the job.

When Recruitee asks for its token, a followed company there says that the app could not read its jobs, and keeps the last ones with their day. A link of one job still works, because the app then reads the public page of the job. The same happens with any system that starts to answer that it wants a key (HTTP 401). After another refusal the app asks the person to paste the text. Before that day, decide if the companies of Recruitee stay in the list.

## Any other page

A link of an unknown site is read once, when the person asks. A link that ends on the first page of its site counts as a closed job. The app looks for the data that the page gives to search engines (`JobPosting` of schema.org), and then for its main text. It does not follow other links of the page.

## Himalayas

[Himalayas](https://himalayas.app) has remote jobs of many companies. The app uses its [public interface](https://himalayas.app/api) without a key. The [terms](https://himalayas.app/terms), clause 113, were read on 2026-12-26. They allow to show the jobs in other apps, with these duties:

- A visible link names Himalayas as the source. The page "Find" has it above the jobs.
- The link to a job stays as the site gives it.
- Answers are kept for a while, and an expired job goes away. The app keeps an answer for one hour, in memory.
- The jobs are not passed on to other parties.

The app asks only when the person presses "Search". A job that the person saves stays in their own list after it closes, as the text of any other job.

## Names of companies

`crates/lg-sources/data/companies.tsv` has the names and boards of about 28,000 companies, so the person can find one without a request. It comes from the employer registry of career-ops, under CC BY 4.0. The page "Find" shows the credit, and [the notice](../crates/lg-sources/data/NOTICE.md) has all of it. `node scripts/build-companies.ts <folder>` makes the file again from a copy of the registry.

`crates/lg-sources/data/countries.tsv` has the countries where a company had open jobs, and the day. It has no jobs. It comes from one slow pass over the public lists of SmartRecruiters and Greenhouse, at one request in a second. A company that is not there can still have jobs in the country. To make it again, run `cargo run -p lg-sources --example countries -- <system>/ <file>` for each system, and then `node scripts/build-countries.ts <day> <files>`.

## Left out

- **Get on Board:** its terms forbid to reproduce its content, and they do not say that the public interface is an exception. It stays out until they answer.
- **Boards that need a key or an account.** The app has no server, so a shared key would be public.

## Add a source

1. Read the terms and the documentation of the site. If they forbid programs or are not clear, stop. Write the date and the answer in this file.
2. For a system that hosts the jobs of many companies, add it to `System` in `systems/board.rs`, with its addresses, and its answer in `systems/answers.rs`. The compiler shows each place that needs it. For an open board, add one module beside `himalayas.rs`.
3. A reader takes bytes and gives jobs. It makes no request. One job that it cannot read never loses the others, and an unknown value stays empty.
4. Ask through `Sites`, never in another way. If the service gives each company its own name, add it to `SHARED_SERVICES`.
5. Write tests with short invented answers in the real shape. Never commit a real answer. Tests and CI never ask a site.
6. Try it once by hand: `cargo run -p lg-sources --example ask -- <link>`.
7. Add the source and its credit to this file, to the page "Find" and, if the app ships its data, to [credits.md](credits.md).
