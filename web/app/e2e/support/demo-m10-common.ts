import { dataOf } from "@bugaboo/api-client";
import { type Page } from "@playwright/test";

import layout from "../../../../tools/dev/sample.json" with { type: "json" };
import { signInThroughApi, type ApiSession, type Instance } from "./accounts.ts";
import { goodWindowInFourThemes, picturesWhileHeld } from "./demo.ts";
import { daysOf, regionOfSession } from "./person-day.ts";
import { sampleNamed, type SamplePerson } from "./sample.ts";
import { changeIssue } from "./timeline.ts";

export type { Instance } from "./accounts.ts";

// What the steps of the exit demo of M10 share (`m10-exit-demo.spec.ts`): the pictures, the people and
// the part of the sample about releases, boards and dashboards (part 9).

/** The timers the sample left running are put away before a step that is not about them. */
export { withoutATimer } from "./demo-m8-common.ts";

/** How long a step of the demo may take: a step signs in, works and takes its pictures in four themes. */
export const STEP_TIMEOUT_MS = 300_000;

/** The pictures of the demo, in the folder of the screenshots. */
const DEMO_M10 = "M10/exit-demo";

/** The part of the sample about releases, boards and dashboards (part 9). */
export const views = layout.issues.work.views;

/** The plan of the goal *Mobile app 2.0* (part 7). */
export const timelinePlan = layout.issues.work.timeline;

/** The screen is good in the four themes and is in the pictures of this demo, as the window shows it. */
export function good(page: Page, step: string): Promise<void> {
  return goodWindowInFourThemes(page, step, DEMO_M10);
}

/** The pictures of this demo while a drag is held, in the four themes. */
export function heldPictures(page: Page, step: string): Promise<void> {
  return picturesWhileHeld(page, step, DEMO_M10);
}

/** Ada Brandt, the first Administrator of the sample. */
export function ada(): SamplePerson {
  return sampleNamed("Ada Brandt");
}

/** Ana Moreno, who makes the board, the calendar and the dashboard and pins them. */
export function ana(): SamplePerson {
  return sampleNamed(views.person);
}

/** Ben Hale, who gets his search by e-mail and has *No access* on a sub-project. */
export function ben(): SamplePerson {
  return sampleNamed(views.colleague);
}

/** Lea Fischer, who plans *Mobile app 2.0*. */
export function lea(): SamplePerson {
  return sampleNamed(timelinePlan.person);
}

/** Ada, signed in at the other end of the API. */
export function adaThroughApi(server: Instance): Promise<ApiSession> {
  return signInThroughApi(server, ada());
}

/** The Issue ID of the issue of the chain with this counting number in the project of part 9. */
export function chainKey(number: number): string {
  return `${views.project}-${String(number)}`;
}

/** The Issue ID of the issue with this title in a project, as the person of the session finds it. */
export async function keyOfTitle(
  session: ApiSession,
  project: string,
  title: string,
): Promise<string> {
  const found = dataOf(
    await session.client.GET("/api/v1/search/issues", {
      params: { query: { q: `project within ${project} and contains "${title}"`, limit: 10 } },
    }),
  );
  for (const each of found.items) {
    if (each.title === title && typeof each.readable_id === "string") {
      return each.readable_id;
    }
  }
  throw new RangeError(`The sample has no issue ${title} in ${project}.`);
}

/** Changes an issue as a person sets it on the issue page, at the other end of the API. */
export async function changeAs(
  server: Instance,
  person: SamplePerson,
  key: string,
  body: Readonly<Record<string, unknown>>,
): Promise<void> {
  const session = await signInThroughApi(server, person);
  await changeIssue(session, key, body);
  await session.dispose();
}

/** The release date of a release of the project of part 9, as the person reads it. */
export async function releaseDateOf(server: Instance, name: string): Promise<string> {
  const session = await signInThroughApi(server, lea());
  const releases = dataOf(
    await session.client.GET("/api/v1/projects/{project}/releases", {
      params: { path: { project: views.project } },
    }),
  );
  await session.dispose();
  for (const release of releases.items) {
    if (release.name === name && typeof release.release_date === "string") {
      return release.release_date;
    }
  }
  throw new RangeError(`The release ${name} has no release date.`);
}

/** How a person writes dates (their *Region*) and the day it is for them now. */
export async function dayOfPerson(
  server: Instance,
  person: SamplePerson,
): Promise<{
  readonly region: Awaited<ReturnType<typeof regionOfSession>>;
  readonly today: string;
}> {
  const session = await signInThroughApi(server, person);
  const region = await regionOfSession(session);
  const { today } = await daysOf(session);
  await session.dispose();
  return { region, today };
}
