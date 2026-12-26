# Dependency audits

This file records the reviewed exceptions of `pnpm run check:audit`. The command fails for every other advisory, and also for warnings about unmaintained packages.

## Rules

- Add an exception to `.cargo/audit.toml` only after a review of the path is written here. Never add one only to make the command pass.
- First look for a release that fixes the problem, or for a way to remove the package.
- Do not accept an exception when data that the app does not control can reach the vulnerable code.
- Review each exception when its parent package has a new release. Remove it when it is not needed, or when its reason is not true any more.

## Typst

Reviewed on 2026-12-25 with Typst 0.15.1, the latest release. These packages come only through Typst, which draws the CV and writes the PDF.

### RUSTSEC-2026-0194 and RUSTSEC-2026-0195, quick-xml

A hostile XML file can take a long time or a lot of memory in `quick-xml` before 0.41. Typst brings version 0.38.4 through `hayagriva` and `citationberg`, and their latest releases still need it.

Typst reads XML with this package in one place: a citation style that comes from a file. The app never gives it one:

- The page file is part of the app and has no citations.
- The texts of a person enter as JSON values, so they cannot be Typst code.
- Typst can read only the page file and that JSON. The app denies every other file, and a test checks it.

The app reads the XML of Word files with its own newer `quick-xml`, which has the fix.

Remove these exceptions when Typst uses `quick-xml` 0.41 or later. Review them before the page file uses citations or reads another file.

### Unmaintained packages

These notices report that nobody maintains the package. None of them reports a vulnerability.

| Advisory          | Package                 | Use in Typst                   | What reaches it in the app                     |
| ----------------- | ----------------------- | ------------------------------ | ---------------------------------------------- |
| RUSTSEC-2025-0141 | `bincode` 1.3.3         | Colors of source code          | Nothing                                        |
| RUSTSEC-2024-0320 | `yaml-rust` 0.4.5       | Colors of source code          | Nothing                                        |
| RUSTSEC-2024-0436 | `paste` 1.0.15          | Macros while it compiles       | Nothing                                        |
| RUSTSEC-2024-0449 | `unsafe-libyaml` 0.2.11 | Files with a bibliography      | Nothing                                        |
| RUSTSEC-2026-0206 | `rustybuzz` 0.20.1      | Order and place of the letters | Texts of the person, with the fonts of the app |
| RUSTSEC-2026-0192 | `ttf-parser` 0.25.1     | Reads fonts                    | Only the fonts of the app                      |

Remove each one when Typst does not need the package.

## Keyring

Reviewed on 2026-12-26 with `keyring` 4.2.0, the latest stable release. It puts the key of a model provider in the storage of the system. On Linux it reaches the Secret Service through `zbus` 5.

### RUSTSEC-2026-0370, RUSTSEC-2026-0371 and RUSTSEC-2026-0372, zvariant, zbus_names and zvariant_derive

These notices report that nobody maintains the three packages alone, because `zbus` 6 contains them. None of them reports a vulnerability. `keyring` 4 needs `zbus` 5, and only a test release of `keyring` 5 exists.

- The packages read and write the messages between the app and the message bus of the session of the user. Only programs of the same user, and the bus itself, can send there. Such a program can already read the files of the app.
- `zvariant_derive` works only while the app compiles.
- No posting, page, imported file or answer of a model goes through them. The only text that the app gives them is the key and its address, and the person writes both.
- Windows does not use them.

Remove these exceptions when a stable `keyring` uses `zbus` 6.
