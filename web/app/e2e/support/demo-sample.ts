import layout from "../../../../tools/dev/sample.json" with { type: "json" };
import { sampleNamed, type SamplePerson } from "./sample.ts";

// What the exit demos on the sample share (`m10-exit-demo.spec.ts`, `m11-exit-demo.spec.ts`): how long a step may
// take, the first Administrator, and the issues of the chain of part 9 in the project of part 9.

/** How long a step of a demo may take: a step signs in, works and takes its pictures in four themes. */
export const STEP_TIMEOUT_MS = 300_000;

/** The part of the sample about releases, boards and dashboards (part 9): its project and its people. */
export const views = layout.issues.work.views;

/** Ada Brandt, the first Administrator of the sample. */
export function ada(): SamplePerson {
  return sampleNamed("Ada Brandt");
}

/** The Issue ID of the issue of the chain with this counting number in the project of part 9. */
export function chainKey(number: number): string {
  return `${views.project}-${String(number)}`;
}
