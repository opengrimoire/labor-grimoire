/** Reads which version a manifest has, with the mark of its files. */
function versionOf(manifest: unknown): string | undefined {
  if (typeof manifest !== "object" || manifest === null || !("version_name" in manifest)) return undefined;
  return typeof manifest.version_name === "string" ? manifest.version_name : undefined;
}

/**
 * Tells whether the app wrote a newer extension than the one that runs. The browser keeps the old one until somebody
 * loads it again.
 *
 * @param running - The manifest of the extension that runs.
 * @param read - Reads the manifest in the folder.
 */
export async function isOld(running: unknown, read: () => Promise<unknown>): Promise<boolean> {
  try {
    const written = versionOf(await read());
    return written !== undefined && written !== versionOf(running);
  } catch (error) {
    console.error(error);
    return false;
  }
}
