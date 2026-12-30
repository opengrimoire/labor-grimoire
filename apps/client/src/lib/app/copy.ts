/** Puts a text on the clipboard. Gives whether it is there. It has to run right after the person pressed something. */
export async function copy(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch (error) {
    console.error(error);
    return false;
  }
}
