# Labor Grimoire

[Español](README.es.md)

A free desktop app for people who look for work. You tell the truth about your work once, and the app helps you to prepare a good application for each job.

![An application with its requirements on the left and the CV on the right](docs/images/application.png)

## What it does

- **Reads your CV** from a PDF, a DOCX, a text or your LinkedIn archive, and asks you to confirm each fact.
- **Reads a job** that you paste, and shows what it asks, which of your facts answer it, and warning signs of a scam.
- **Makes a CV and a letter for each job**, as PDF and DOCX, only with facts that you confirmed. Each line shows where it comes from.
- **Collects the open questions of all your applications** in one list, so you answer each one once.
- **Fills the form in your browser**, and leaves the last look and the button to you.
- **Remembers what you sent**, and when to ask again.

It works in English and Spanish, and each document can be in either language.

## What it never does

- It never invents or improves a fact, and it never gives you a score.
- It never sends an application, accepts a declaration or creates an account.
- It never answers questions about your age, gender, race, health, religion or family.
- It has no account, no ads and no telemetry. Your data stays on your computer. [Privacy](docs/privacy.md) has the details.

You can use an AI for some words, with a copied text or with your own key. It is off at the start, nothing needs it, and the app marks words that your facts do not support.

## Install

There is no download yet, so you make the package from the code. It works on Linux and Windows. You need the version of Node in `.node-version`, [pnpm](https://pnpm.io), [Rust](https://rustup.rs) and the [system libraries of Tauri](https://v2.tauri.app/start/prerequisites/).

```sh
git clone https://github.com/opengrimoire/labor-grimoire.git
cd labor-grimoire
pnpm install
pnpm run package
```

The package is in `target/release/bundle`: a `.deb` for Debian and Ubuntu, or an installer for Windows. On Debian and Ubuntu:

```sh
sudo apt install ./target/release/bundle/deb/*.deb
```

To fill forms, open the settings of the app and follow the steps of "Browser extension". It works with Chrome, Chromium, Brave and Edge.

## Know its limits

- The app reads files and jobs with rules, and rules make mistakes. You see and correct everything before it counts.
- It can miss a sign of a scam. No warning does not mean that a job is safe.
- The filling of forms is tested with Greenhouse, Lever, Ashby and Workable. In other forms it can leave more fields to you.
- A browser that was installed from Snap or Flatpak probably cannot reach the app.

## Take part

[CONTRIBUTING.md](CONTRIBUTING.md) says how to start. The license is [AGPL 3.0](LICENSE), and [credits](docs/credits.md) names the work of others in the app.
