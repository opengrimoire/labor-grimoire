# Contributing

Bugs, ideas and code are welcome. For a large change, open an issue first.

## Never share real applications

A CV is a whole working life. Never put a real CV, a real application, a real answer or a real name in an issue, a test, a log or a commit. Tests use invented people and invented companies. When a real file shows a bug, make a small invented file with the same bug.

Never submit or fill a real application form to test something. `fixtures/forms` has local pages.

## Set up

You need the version of Node in `.node-version`, [pnpm](https://pnpm.io), [Rust](https://rustup.rs) and the [system libraries of Tauri](https://v2.tauri.app/start/prerequisites/).

```sh
pnpm install
pnpm run setup
pnpm run app
```

`pnpm run dev` shows only the interface, in a browser, with an invented person.

## Before a pull request

1. Work in a branch from `dev`, and open the pull request into `dev`.
2. Put the test beside the code that it protects.
3. Correct the document that describes what you changed.
4. Run `pnpm run format`, `pnpm run validate` and `pnpm run scenario`.
5. Write each commit message in one line with a prefix, such as `fix(forms): read a date with a month name`, and sign your commits.

## What we do not accept

- A form that is sent, a declaration that is accepted, or an account that is created without the person.
- A line of a document without a confirmed fact, or a guessed answer.
- A score of a person or of a job.
- Automation of a site that forbids it, or a way around a block or a captcha.
- Telemetry, ads, or a server that the app needs.

## Where to read

- [Architecture](docs/architecture.md): the parts and how they talk.
- [Interface](docs/ui.md): the look, the words and the behavior.
- [Sources of jobs](docs/sources.md): what the app asks from sites, and how to add one.
- [Warnings about a job](docs/warnings.md): each sign and how well it works.
- [Privacy](docs/privacy.md): what stays and what leaves.
- [Dependency audits](docs/dependency-audits.md) and [credits](docs/credits.md).

Your contributions have the license of the project, [AGPL 3.0](LICENSE).
