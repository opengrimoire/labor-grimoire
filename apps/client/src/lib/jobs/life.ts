import { OUTCOMES, type Happened, type JobRow, type JobState, type Outcome, type Remind } from "$lib/backend";
import type { Texts } from "$lib/texts/en";
import type { DotShape } from "$lib/ui/shapes";

export const LIFE_SHAPES: Readonly<Record<JobState, DotShape>> = {
  saved: "empty",
  preparing: "inner",
  needs_you: "half",
  ready: "full",
  sent: "done",
  talking: "talk",
  closed: "ended",
};

/** An application that nobody sent can only end because the person does not want it. */
const UNSENT_ENDS: readonly Outcome[] = ["withdrawn"];

/** Something that the person can say about an application, with its words. */
export interface LifeStep {
  readonly label: string;
  readonly happened: Happened;
}

/** Where an application is. One that ended says how. */
export function stateText(t: Texts["jobs"]["life"], row: JobRow): string {
  return row.closed ? t.ends[row.closed.outcome] : t.states[row.state];
}

/** What the person can say now, in the order of the core. */
export function stepsOf(t: Texts["jobs"]["life"], row: JobRow): LifeStep[] {
  const ends = row.sent === null ? UNSENT_ENDS : OUTCOMES;
  return row.can.flatMap((action): LifeStep[] => {
    switch (action) {
      case "prepare": {
        const label = row.state === "saved" ? t.prepare : t.prepareAgain;
        return [{ label, happened: { event: "prepare" } }];
      }
      case "send":
        return [{ label: t.send, happened: { event: "send", on: null } }];
      case "talk":
        return [{ label: t.talk, happened: { event: "talk" } }];
      case "close":
        return ends.map((outcome) => ({
          label: t.close[outcome],
          happened: { event: "close", outcome, on: null },
        }));
      case "back":
        return [{ label: t.back, happened: { event: "back" } }];
    }
  });
}

/** What the person can say about the day to write to an employer again, with its words. */
export interface ReminderStep {
  readonly label: string;
  readonly remind: Remind;
}

/** Only an application that was sent and did not end has such a day. */
export function remindersOf(t: Texts["jobs"]["life"], row: JobRow): ReminderStep[] {
  if (row.sent === null || row.closed !== null) return [];
  const later: ReminderStep = { label: t.wroteAgain, remind: { remind: "later" } };
  return row.next === null ? [later] : [later, { label: t.noReminder, remind: { remind: "never" } }];
}
