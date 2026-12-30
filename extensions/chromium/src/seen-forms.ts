import type { PageForm } from "./messages";

type Form = Extract<PageForm, { is: "form" }>;

/**
 * Leaves out the forms that the person cannot see. A page inside one of another site cannot know whether it is seen,
 * so the page around it says which sites it shows and which ones it hides.
 *
 * @param systemOf - Names what a site belongs to. The address of a frame can lead to another site of the same system.
 */
export function seenForms<T extends { readonly form: Form }>(
  forms: readonly T[],
  systemOf: (site: string) => string,
): readonly T[] {
  const seen = forms.filter(({ form }) => !form.is_inside);
  // The list grows while the loop walks it, because a frame can show another frame.
  for (const { form: around } of seen) {
    const hidden = new Set(around.hidden_frames.map(systemOf));
    const shown = new Set(around.frames.map(systemOf).filter((system) => !hidden.has(system)));
    for (const one of forms) {
      if (!seen.includes(one) && shown.has(systemOf(new URL(one.form.page).origin))) seen.push(one);
    }
  }
  return seen;
}
