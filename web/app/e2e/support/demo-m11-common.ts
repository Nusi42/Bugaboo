import { dataOf } from "@bugaboo/api-client";
import { expect, type Page } from "@playwright/test";

import layout from "../../../../tools/dev/sample.json" with { type: "json" };
import { documentAddress } from "../../src/shared/document-address.ts";
import { signInThroughApi, type ApiSession, type Instance } from "./accounts.ts";
import { goodWindowInFourThemes } from "./demo.ts";
import { withoutATimer } from "./demo-m8-common.ts";
import { sampleNamed, type SamplePerson } from "./sample.ts";

export type { Instance } from "./accounts.ts";

// What the steps of the exit demo of M11 share (`m11-exit-demo.spec.ts`): the pictures, the people and
// the part of the sample about documents (part 10).

/** How long a step of the demo may take: a step signs in, works and takes its pictures in four themes. */
export const STEP_TIMEOUT_MS = 300_000;

/** The pictures of the demo, in the folder of the screenshots. */
const DEMO_M11 = "M11/exit-demo";

/** The part of the sample about documents (part 10). */
export const plan = layout.issues.work.documents;

/** The screen is good in the four themes and is in the pictures of this demo, as the window shows it. */
export function good(page: Page, step: string): Promise<void> {
  return goodWindowInFourThemes(page, step, DEMO_M11);
}

/** Ada Brandt, the first Administrator of the sample. */
export function ada(): SamplePerson {
  return sampleNamed("Ada Brandt");
}

/** Ana Moreno, a Contributor on *Website* and in the group *Design*. */
export function ana(): SamplePerson {
  return sampleNamed(layout.issues.work.views.person);
}

/** Ben Hale, who has *No access* on a sub-project of *Website* and is not in the group *Design*. */
export function ben(): SamplePerson {
  return sampleNamed(plan.colleague);
}

/** Lea Fischer, who writes *Login flow* and holds the lock of the wireframes. */
export function lea(): SamplePerson {
  return sampleNamed(plan.locked.by);
}

/** The Issue ID of the issue of the chain with this counting number (part 9). */
export function chainKey(number: number): string {
  return `${plan.project}-${String(number)}`;
}

/** The address of the folder, page or file of a project with this name, in a folder or at the top. */
async function addressIn(
  session: ApiSession,
  project: string,
  folder: string | undefined,
  name: string,
): Promise<string> {
  const entries = dataOf(
    await session.client.GET("/api/v1/projects/{project}/documents", {
      params: { path: { project }, query: folder === undefined ? {} : { folder } },
    }),
  ).items;
  const id = entries.find((entry) => entry.name === name)?.id;
  if (id === undefined || id === null) {
    throw new RangeError(`The sample has no ${name} in ${project}.`);
  }
  return id;
}

/**
 * The address of a document of the sample: in a folder at the top of its project, or at the top, as `reader` finds it
 * (Ada, unless the folder is restricted to a group she is not in).
 */
export async function documentOf(
  server: Instance,
  project: string,
  folder: string | null,
  name: string,
  reader: SamplePerson = ada(),
): Promise<string> {
  const session = await signInThroughApi(server, reader);
  const inside = folder === null ? undefined : await addressIn(session, project, undefined, folder);
  const id = await addressIn(session, project, inside, name);
  await session.dispose();
  return id;
}

/** Opens a document of the sample by its address and waits for its name. */
export async function openDocumentAt(
  page: Page,
  project: string,
  id: string,
  name: string,
): Promise<void> {
  await page.goto(documentAddress(project, id, name));
  await expect(page.locator('[data-part="document-head.name"]')).toBeVisible();
}

/** Signs the browser out by forgetting its cookies, so another person can sign in. */
export async function forget(page: Page): Promise<void> {
  await page.context().clearCookies();
}

/**
 * The timers the sample left running are put away before the demo, which is not about them: the note of a timer that
 * ran longer than a work day would stand over every picture.
 */
export async function putTheTimersAway(server: Instance): Promise<void> {
  await Promise.all([ada(), ana(), ben(), lea()].map((person) => withoutATimer(server, person)));
}

/** Where the preview of a file of the sample stands now, as `reader` reads the file. */
export async function previewOf(
  server: Instance,
  project: string,
  id: string,
  reader: SamplePerson,
): Promise<string | undefined> {
  const session = await signInThroughApi(server, reader);
  const read = dataOf(
    await session.client.GET("/api/v1/projects/{project}/documents/{document}", {
      params: { path: { project, document: id } },
    }),
  );
  await session.dispose();
  return read.file?.preview ?? undefined;
}
