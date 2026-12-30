/**
 * Checks the package that `pnpm run package` made for this system: its size, the files in it, and that the program for
 * the browsers starts from it. On Linux it only unpacks the package. On Windows it installs the app and removes it
 * again, so there it is only for a computer without the app, such as the one of the CI.
 *
 * With a folder as the argument, the unpacked package of Linux stays there.
 */
import { execFileSync, spawnSync } from "node:child_process";
import { access, mkdtemp, readdir, rm, stat } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { setTimeout as wait } from "node:timers/promises";

/** Megabytes of the file that a person downloads. */
const MOST_SIZE = 45;
/** What the program for the browsers says to anyone else. */
const REFUSAL = "only the extension of the app can use this program";
/** Milliseconds until the uninstaller, which works after its first program ended, has to be done. */
const LONGEST_REMOVAL = 30_000;

interface Package {
  /** The folder of the packages of this system, and the end of their names. */
  readonly folder: string;
  readonly end: string;
  /** What has to be inside, from the folder where it is unpacked. */
  readonly files: readonly string[];
  readonly host: string;
}

const LINUX: Package = {
  folder: "deb",
  end: ".deb",
  files: ["usr/bin/labor-grimoire", "usr/share/doc/labor-grimoire/copyright"],
  host: "usr/bin/labor-host",
};
const WINDOWS: Package = {
  folder: "nsis",
  end: "-setup.exe",
  files: ["labor-grimoire.exe", "uninstall.exe"],
  host: "labor-host.exe",
};

/** The folder where cargo builds. */
function target(): string {
  const answer: unknown = JSON.parse(
    execFileSync("cargo", ["metadata", "--no-deps", "--format-version=1", "--locked"], {
      encoding: "utf8",
      maxBuffer: 64 * 1024 * 1024,
    }),
  );
  if (typeof answer === "object" && answer !== null && "target_directory" in answer) {
    const folder = answer.target_directory;
    if (typeof folder === "string") return folder;
  }
  throw new Error("cargo did not say where it builds");
}

/** The only package of this system. */
async function find(kind: Package): Promise<string> {
  const folder = path.join(target(), "release/bundle", kind.folder);
  const names = (await readdir(folder)).filter((name) => name.endsWith(kind.end));
  const [name] = names;
  if (name === undefined || names.length > 1)
    throw new Error(`${folder} has ${String(names.length)} packages`);
  return path.join(folder, name);
}

/** Removes the app from Windows, and waits until its programs are gone. */
async function uninstall(folder: string): Promise<void> {
  execFileSync(path.join(folder, "uninstall.exe"), ["/S"]);
  const end = Date.now() + LONGEST_REMOVAL;
  while ((await readdir(folder).catch(() => [])).some((name) => name.startsWith("labor-"))) {
    if (Date.now() > end) throw new Error("the uninstaller left the programs");
    await wait(500);
  }
  console.log("pass  the uninstaller removes the programs");
}

async function check(kind: Package, folder: string): Promise<void> {
  const file = await find(kind);
  const size = (await stat(file)).size / 1024 / 1024;
  if (size > MOST_SIZE) throw new Error(`${path.basename(file)} has ${size.toFixed(1)} MB`);
  console.log(`pass  ${path.basename(file)}: ${size.toFixed(1)} MB (limit ${String(MOST_SIZE)})`);
  if (kind === LINUX) execFileSync("dpkg-deb", ["--extract", file, folder]);
  // The installer wants the folder last and without quotes, so the folder can have no space.
  else execFileSync(file, ["/S", `/D=${folder}`]);
  for (const name of [...kind.files, kind.host]) {
    await access(path.join(folder, name));
    console.log(`pass  it has ${name}`);
  }
  const { stderr, error } = spawnSync(path.join(folder, kind.host), { encoding: "utf8", input: "" });
  if (error !== undefined) throw error;
  if (!stderr.includes(REFUSAL)) throw new Error(`the program for the browsers says: ${stderr}`);
  console.log("pass  the program for the browsers starts, and refuses a stranger");
  if (kind === WINDOWS) await uninstall(folder);
}

const [given] = process.argv.slice(2);
const folder = given === undefined ? await mkdtemp(path.join(tmpdir(), "lg-package-")) : path.resolve(given);
try {
  await check(process.platform === "win32" ? WINDOWS : LINUX, folder);
} finally {
  if (given === undefined) await rm(folder, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
}
