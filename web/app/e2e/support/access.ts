import { dataOf, type Schema } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { expect, type Locator, type Page } from "@playwright/test";

import { ada, createPerson, ownId, type Person, signInThroughApi } from "./accounts.ts";
import { type ApiSession } from "./api.ts";
import { type Instance } from "./server.ts";
import { layoutOf } from "./layout.ts";
import { inOrder } from "./sequence.ts";
import { escaped } from "./showcase-masks.ts";
import { peopleSentence } from "../../src/shared/people-sentence.ts";

export const ana: Person = {
  name: "Ana Analyst",
  email: "ana@example.test",
  password: ada.password,
};

export const lea: Person = {
  name: "Lea Lead",
  email: "lea@example.test",
  password: ada.password,
};

/** The roles of the starting set, by the name people read. */
export const roleName = {
  administrator: t("starting-role.administrator"),
  projectLead: t("starting-role.project-lead"),
  teamMember: t("starting-role.team-member"),
  viewer: t("starting-role.viewer"),
  hr: t("starting-role.hr"),
  contributor: t("starting-role.contributor"),
  guest: t("starting-role.guest"),
} as const;

/** The IDs of the roles of the organization by name, as an administrator lists them. */
export async function roleIds(admin: ApiSession): Promise<ReadonlyMap<string, string>> {
  const table = dataOf(await admin.client.GET("/api/v1/field-permissions"));
  return new Map(table.roles.map((role) => [role.name, role.id]));
}

/** The ID of a role of the organization, found by its name, as an administrator lists them. */
export async function roleId(admin: ApiSession, name: string): Promise<string> {
  const found = (await roleIds(admin)).get(name);
  if (found === undefined) {
    throw new TypeError(`The organization has no role called ${name}.`);
  }
  return found;
}

/**
 * The fields a role cannot see, as the table of field permissions says them (one source with the
 * server): a built-in field by its word, an own field by its ID.
 */
export async function fieldsHiddenFrom(
  admin: ApiSession,
  role: string,
): Promise<readonly string[]> {
  const table = dataOf(await admin.client.GET("/api/v1/field-permissions"));
  const hidden: string[] = [];
  for (const row of table.rows) {
    for (const cell of row.cells) {
      if (cell.role === role && cell.level === "hidden") {
        hidden.push(row.subject);
        break;
      }
    }
  }
  return hidden;
}

/** Makes a group through the API and returns its ID. */
export async function createGroup(admin: ApiSession, name: string): Promise<string> {
  return dataOf(await admin.client.POST("/api/v1/groups", { body: { name } })).id;
}

/** Puts a person into a group, through the API. */
export async function addToGroup(admin: ApiSession, group: string, person: string): Promise<void> {
  await admin.client.PUT("/api/v1/groups/{group}/members/{person}", {
    params: { path: { group, person } },
  });
}

/** Sets the level of a role for a field, in the whole organization or in a project (an ID). */
export async function setFieldLevel(
  admin: ApiSession,
  where: { readonly role: string; readonly field: Schema<"FieldKey">; readonly project?: string },
  level: Schema<"FieldLevel"> | null,
): Promise<void> {
  await admin.client.PUT("/api/v1/field-permissions/{role}/{field}", {
    params: {
      path: { role: where.role, field: where.field },
      ...(where.project === undefined ? {} : { query: { project: where.project } }),
    },
    body: { level },
  });
}

/** Sets how a role sees people of one kind, in the whole organization. */
export async function setPeopleLevel(
  admin: ApiSession,
  where: { readonly role: string; readonly kind: Schema<"PeopleKind"> },
  level: Schema<"PeopleLevel">,
): Promise<void> {
  await admin.client.PUT("/api/v1/people-visibility/{role}/{people_kind}", {
    params: { path: { role: where.role, people_kind: where.kind } },
    body: { level },
  });
}

/** Takes away what a project set for a field and a role, so the level from above counts again. */
export function forgetFieldLevel(
  admin: ApiSession,
  project: string,
  role: string,
  field: Schema<"FieldKey">,
): Promise<void> {
  return setFieldLevel(admin, { role, field, project }, null);
}

/**
 * The level of one role for one field or kind, wherever the screen keeps it: the compact cell of the matrix on a
 * computer (a mark whose name says the field, the role and the level, UX §5.2), and the list of the chosen role on a
 * phone and on a tablet.
 */
export async function levelList(page: Page, subject: string, role: string): Promise<Locator> {
  if (layoutOf(page) === "computer") {
    const cell = t("access.cell-label", { subject, role });
    return page
      .locator('[data-part~="access.matrix-cell"]')
      .getByLabel(new RegExp(`^${escaped(cell)}: `, "u"));
  }
  await page.getByLabel(t("common.choose-role"), { exact: true }).selectOption({ label: role });
  return page.getByLabel(subject, { exact: true });
}

/** Expects the level, by its words in full (*Can see*), in a cell of the matrix or a list of a phone. */
export async function expectLevel(list: Locator, page: Page, level: string): Promise<void> {
  await (layoutOf(page) === "computer"
    ? expect(list).toHaveAccessibleName(new RegExp(`: ${escaped(level)}[.]`, "u"))
    : expect(list.locator("option:checked")).toHaveText(level));
}

/** Expects where a level comes from, also to a screen reader: in the name of a compact cell, or by a phone's list. */
export async function expectOrigin(list: Locator, page: Page, origin: string): Promise<void> {
  if (layoutOf(page) === "computer") {
    await expect(list).toHaveAccessibleName(new RegExp(escaped(origin), "u"));
    return;
  }
  await expect(around(list)).toContainText(origin);
  await expect(list).toHaveAccessibleDescription(origin);
}

/** Picks a level, by its words in full, and waits until the server has it (*Saved*). */
export async function pickLevel(list: Locator, page: Page, level: string): Promise<void> {
  if (layoutOf(page) === "computer") {
    await list.click();
    await page.getByRole("dialog").getByRole("button", { name: level, exact: true }).click();
  } else {
    await list.selectOption({ label: level });
  }
  await expect(page.getByText(t("save.saved"), { exact: true })).toBeVisible();
}

/** The cell or the item around a list of levels: where its source is told (*From ACME*) and *Reset* is. */
export function around(list: Locator): Locator {
  return list.locator("xpath=ancestor::*[self::td or self::li][1]");
}

/** An administrator at the other end of the API, signed in with the password of the first start. */
export function signedInAdmin(server: Instance): Promise<ApiSession> {
  return signInThroughApi(server, ada);
}

/** Whom a row of *Who has which role* is for: a person or a group (by ID). */
type Who = { readonly person: string } | { readonly group: string };

/**
 * Gives a role, by its ID, the way *Who has which role* does: for the whole organization, or on a
 * project (given by its short name), by default with its sub-projects (M2-F92).
 */
async function give(
  admin: ApiSession,
  who: Who,
  role: string,
  project: string | null,
  appliesTo: Schema<"AppliesTo">,
): Promise<void> {
  await (project === null
    ? admin.client.POST("/api/v1/assignments", { body: { who, role } })
    : admin.client.POST("/api/v1/projects/{project}/assignments", {
        params: { path: { project: await projectIdOf(admin, project) } },
        body: { who, role, applies_to: appliesTo },
      }));
}

/** Gives a person a role, by its name: for the whole organization, or on a project and its sub-projects. */
export async function giveRole(
  admin: ApiSession,
  person: string,
  role: string,
  project: string | null,
  appliesTo: Schema<"AppliesTo"> = "project-and-sub-projects",
): Promise<void> {
  await give(admin, { person }, await roleId(admin, role), project, appliesTo);
}

/** Makes a role called `name` that holds only `permissions` and gives it to a person (by ID) for the whole organization. */
export async function giveRoleWithOnly(
  admin: ApiSession,
  person: string,
  name: string,
  permissions: Schema<"NewRoleBody">["permissions"],
): Promise<void> {
  dataOf(
    await admin.client.POST("/api/v1/roles", {
      body: { name, permissions: [...permissions], two_step: false },
    }),
  );
  await giveRole(admin, person, name, null);
}

/** Gives a person a role that is known by its ID (a role made a moment ago, among very many). */
export function giveRoleById(admin: ApiSession, person: string, role: string): Promise<void> {
  return give(admin, { person }, role, null, "project-and-sub-projects");
}

/** Gives a group a role, by its name: for the whole organization, or on a project and its sub-projects. */
export async function giveGroupRole(
  admin: ApiSession,
  group: string,
  role: string,
  project: string | null,
): Promise<void> {
  await give(admin, { group }, await roleId(admin, role), project, "project-and-sub-projects");
}

/** A person who is made, and the role they are given on a project and its sub-projects. */
export interface WithRole {
  readonly person: Person;
  readonly role: string;
  readonly project: string;
}

/** Makes an account for each person and gives each the role they are named with (M2-F92). */
export async function createPeopleWithRoles(
  server: Instance,
  admin: ApiSession,
  who: readonly WithRole[],
): Promise<void> {
  await inOrder(
    who.map(({ person, role, project }) => async () => {
      const session = await createPerson(server, admin, person);
      await giveRole(admin, await ownId(session), role, project);
      await session.dispose();
    }),
  );
}

/** The ID of a project, found by its address (a short name). */
export async function projectIdOf(admin: ApiSession, shortName: string): Promise<string> {
  const found = dataOf(
    await admin.client.GET("/api/v1/projects/{project}", {
      params: { path: { project: shortName } },
    }),
  );
  return found.project.id;
}

/**
 * Chooses whom to check, and where when `place` is named, on the page of *Check access*: the
 * search finds them and the radio button picks them.
 */
export async function check(
  page: Page,
  place: string | null,
  person: { readonly name: string },
): Promise<void> {
  if (place !== null) {
    await page.getByLabel(t("check-access.place-search")).fill(place);
    await page.getByRole("radio", { name: new RegExp(place, "u") }).check();
  }
  await page.getByLabel(t("check-access.person-search")).fill(person.name);
  await page.getByRole("radio", { name: person.name }).check();
}

/** What stands for the list of kinds while the start of a sentence of the preview is worked out: a word no sentence has. */
const KINDS_HERE = "KINDS-HERE";

/**
 * The line of the preview under *Who sees people* for one level: the sentence that names the kinds of people
 * information the chosen role has at that level (PRIV-12, M5-F135).
 */
export function peoplePreviewLine(page: Page, level: Schema<"PeopleLevel">): Locator {
  // The sentence the screen writes, up to the kinds it names: the three levels start differently.
  const start = peopleSentence(level, KINDS_HERE).split(KINDS_HERE)[0] ?? "";
  return page.locator('[data-part="access.preview-line"]').filter({ hasText: start });
}
