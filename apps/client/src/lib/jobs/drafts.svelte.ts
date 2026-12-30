import type { Condition, FactKind, Level } from "$lib/backend";

/** Where a new fact goes: a kind of the person, or `entry:` and the name of a job or study. */
export type Where = "skill" | "certificate" | "license" | "language" | `entry:${string}`;

/** A fact that the person writes in the margin. It is not in the profile yet. */
export class AnswerDraft {
  text = $state("");
  where = $state<Where>("skill");
  /** Code of the language, when the fact is that the person speaks it. */
  spoken = $state("");
  level = $state<Level | null>(null);

  constructor(condition: Condition | null) {
    if (condition === "language" || condition === "license") this.where = condition;
    else if (condition === "education") this.where = "certificate";
  }

  /** The job or study where it goes, or nothing when it belongs to the person. */
  get entry(): string | null {
    return this.where.startsWith("entry:") ? this.where.slice("entry:".length) : null;
  }

  get kind(): FactKind {
    switch (this.where) {
      case "skill":
      case "license":
        return { kind: this.where };
      case "certificate":
        return { kind: "certificate", organization: "", date: null };
      case "language":
        return { kind: "language", language: this.spoken, level: this.level };
      default:
        return { kind: "statement" };
    }
  }
}
