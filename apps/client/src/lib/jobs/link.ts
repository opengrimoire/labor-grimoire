/** Whether a text is only the address of a page, and so not the text of a job. */
export function isOnlyLink(text: string): boolean {
  return /^(?:https?:\/\/|www\.)\S+$/iu.test(text.trim());
}
