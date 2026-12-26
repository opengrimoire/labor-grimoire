# Architecture

Labor Grimoire is a desktop app with a browser extension. Everything that it knows is on the computer of the person, and the project has no server.

## The way of an application

1. The person imports a CV or writes facts, and confirms them. This is the profile.
2. A job comes in as text, as a link, from the extension, or from a company that the person follows. The app finds what it asks.
3. The app chooses the confirmed facts that answer the job, and makes a CV and a letter from them.
4. It reads the questions of the form. It answers what the person said before, and puts the rest in one list, where one answer serves every job that asks the same.
5. The person looks at the application. The extension writes the answers in the form, and the person sends it.
6. The app keeps an exact copy of what was sent, and says when to ask again.

## Parts

| Part                    | What it does                                                                                      |
| ----------------------- | ------------------------------------------------------------------------------------------------- |
| `crates/lg-core`        | Types and rules: facts, postings, plans, letters, the life of an application                      |
| `crates/lg-import`      | CV files and archives to draft facts                                                              |
| `crates/lg-jobs`        | The text of a job to its requirements and [warnings](warnings.md)                                 |
| `crates/lg-match`       | Which facts answer a job, and which ones fit in a page                                            |
| `crates/lg-document`    | One document model to PDF, DOCX and text                                                          |
| `crates/lg-forms`       | What a question asks, the saved answers, and the plan to fill a form                              |
| `crates/lg-sources`     | The only part that opens a connection to the network. [Sources of jobs](sources.md) has its rules |
| `crates/lg-ai`          | The optional help: the text that leaves, the answer, and the words that no fact supports          |
| `crates/lg-store`       | The SQLite database, its migrations and the backup                                                |
| `crates/lg-host`        | The messages of the extension, and the small program that carries them                            |
| `crates/lg-app`         | The use cases. It joins the other crates                                                          |
| `apps/client/src-tauri` | The desktop program: the window, the dialogs and the commands of Tauri                            |
| `apps/client`           | The interface, in Svelte 5. [Interface](ui.md) has its rules                                      |
| `extensions/chromium`   | The extension, without packages at run time                                                       |

`lg-app` is the only door to the product. The commands of Tauri, the extension and `pnpm run scenario` call the same functions, so the scenario proves what the app does. A command only translates. No crate in `crates/` depends on Tauri.

## Between the interface and Rust

The interface calls `apps/client/src/lib/backend`, which has one typed function for each command and checks each answer before it uses it. `fixtures/boundary` has examples of both directions, and the tests of both sides read them.

`pnpm run dev` shows the interface in a browser. There a small server (`crates/lg-app/examples/bridge.rs`) stands in for Tauri, and calls the same functions with an invented person.

## Between the browser and the app

The browser starts `labor-host` when the extension wants to say something. This program knows no data. It carries messages between the extension and the open app, through a socket on Linux and a named pipe on Windows that only the user can open.

- When the app is closed, a saved job waits in a folder, and the app takes it at its next start.
- The app puts the extension and this program in its own data folder, and tells the browsers where they are. The person adds the extension by hand, because it is not in a store.
- The extension reads a page only when the person opens its popup there. It never presses a button of the page.
- Before it writes, it checks that the form is still the one that the person saw. After it writes, it reads each field again.

## Data

The folder is `org.opengrimoire.labor` in the place where the system keeps the data of programs: `~/.local/share` on Linux and `%APPDATA%` on Windows. A development build uses `org.opengrimoire.labor.dev`.

- `labor.sqlite` has everything that the person said, the jobs, and the copies of what was sent.
- `documents/` has files that the app can make again at any time.
- A migration that was published never changes. A database of a newer version is not opened.
- Only one window of the app uses the folder at a time.

One type, `Life` in `lg-core`, has the state of an application and all its transitions. Undo keeps the state before each change, so a state is never calculated backward.

## Budgets

`pnpm run measure` and `pnpm run measure:app` fail over these limits. A test of the browser protects the list with 5,000 jobs.

The goal of memory is not proven. The tests run without a graphics card, where the web view draws in software. There the app has about 520 MB after a CV and 5 jobs, and it hardly grows after the third job. Of that, about 240 MB are pages of programs and libraries. A real desktop on Linux and WebView2 on Windows are not measured yet.

| What                                                   | Limit          |
| ------------------------------------------------------ | -------------- |
| Memory of the app with its web view, on a desktop      | 300 MB (goal)  |
| The same, on a virtual display without a graphics card | 600 MB         |
| Memory of the program for the browser                  | 10 MB          |
| Package that a person downloads                        | 45 MB          |
| Start until the window can be used                     | 2 s            |
| One application without AI, and 20 of them             | 1 s and 20 s   |
| New preview after a changed line                       | 200 ms         |
| Import of a CV with 3 pages                            | 3 s            |
| Processor while nobody touches the app                 | 1% of one core |

## Taken from a sibling project

The way to install the extension and to talk with the browser started from [Ganbaru](https://github.com/opengrimoire/ganbaru), which has the same owner and license.
