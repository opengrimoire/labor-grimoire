import { steps } from "./job";
import { array, object, string, type Infer } from "./schema";

/** The fields of a contact, in their order. They match `ContactField` in `crates/lg-core/src/journal.rs`. */
export const CONTACT_FIELDS = ["name", "role", "email", "phone"] as const;
export type ContactField = (typeof CONTACT_FIELDS)[number];

/** Reads `JournalView` in `crates/lg-app/src/journal.rs`. */
export const journalView = object({
  notes: string,
  contacts: array(object({ id: string, name: string, role: string, email: string, phone: string })),
  ...steps,
});

export type JournalView = Infer<typeof journalView>;
export type JobContact = JournalView["contacts"][number];

/** A change of the notes or the contacts. It matches `JournalChange` in `crates/lg-core/src/journal.rs`. */
export type JournalChange =
  | { readonly change: "write_notes"; readonly text: string }
  | { readonly change: "add_contact" | "remove_contact"; readonly id: string }
  | {
      readonly change: "write_contact";
      readonly id: string;
      readonly field: ContactField;
      readonly text: string;
    };
