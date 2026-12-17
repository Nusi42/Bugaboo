import { dataOf, type ReadonlyDeep, type Schema } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import type { Page } from "@playwright/test";

import { paths } from "../../src/shared/paths.ts";
import { signedInAdmin } from "./access.ts";
import { type ApiSession } from "./api.ts";
import { prepareWeb, webIssues } from "./issues.ts";
import { layoutOf } from "./layout.ts";
import { chooseFromMore } from "./search-bar.ts";
import { turnAiAppsAndAgentsOn } from "./organization.ts";

/** An agent as a list of agents gives it; the tests only read it. */
export type ListedAgent = ReadonlyDeep<Schema<"AgentItem">>;

/** How many scenes this server has had: agent names are taken for good, so each scene has names of its own. */
let scenesMade = 0;

/** The saved search of the standing rule of the scene. */
export const ruleSearchName = "New bugs in Website";

/** What a scene of agents holds, by ID. */
export interface AgentsScene {
  readonly admin: ApiSession;
  /** The names of the two agents of this scene. */
  readonly names: { readonly fixer: string; readonly sorter: string };
  /** Stops every agent of the administrator, so the next scene starts without work, and signs out. */
  readonly dispose: () => Promise<void>;
  readonly fixer: string;
  readonly sorter: string;
  readonly search: string;
  readonly project: string;
}

/**
 * Gets a server ready for the tests of agents: the one `prepareWeb` makes, with AI apps and agents
 * switched on as an administrator does (both start off).
 */
export async function prepareWebWithAgents(
  server: Parameters<typeof signedInAdmin>[0],
): Promise<void> {
  await prepareWeb(server);
  const admin = await signedInAdmin(server);
  await turnAiAppsAndAgentsOn(admin);
  await admin.dispose();
}

/** Creates an agent for the person of the session; its ID. */
export async function createAgent(session: ApiSession, name: string): Promise<string> {
  const made = dataOf(await session.client.POST("/api/v1/agents", { body: { name } }));
  if (made.id === undefined || made.id === null) {
    throw new TypeError("The server made an agent without an ID.");
  }
  return made.id;
}

/** Takes every key of an agent back, so a picture of its page starts from the same keys in every theme. */
export async function takeKeysBack(session: ApiSession, agent: string): Promise<void> {
  const record = dataOf(
    await session.client.GET("/api/v1/agents/{agent}", { params: { path: { agent } } }),
  );
  await Promise.all(
    record.keys.map((key: Schema<"AccessKeyBody">) =>
      session.client.DELETE("/api/v1/agents/{agent}/keys/{access_key}", {
        params: { path: { agent, access_key: key.id } },
      }),
    ),
  );
}

/** Opens the page of an agent from *My agents*, makes a key with the form and stops at the key that is shown once. */
export async function createKeyOnPage(
  page: Page,
  agentName: string,
  keyName: string,
  password: string,
): Promise<void> {
  await page.goto(paths.myAgents);
  await page.getByRole("link", { name: agentName, exact: true }).click();
  await page.getByRole("button", { name: t("agents.key-create"), exact: true }).click();
  const form = page.getByRole("region", { name: t("agents.key-create"), exact: true });
  await form.getByLabel(t("agents.key-name")).fill(keyName);
  await form.getByLabel(t("field.confirm-password"), { exact: true }).fill(password);
  await form.getByRole("button", { name: t("agents.key-create-confirm") }).click();
}

/** Takes the key back on the page of its agent, answering the question. */
export async function takeKeyBackOnPage(page: Page, keyName: string): Promise<void> {
  await page
    .getByRole("button", { name: t("agents.key-take-back-name", { name: keyName }) })
    .click();
  await page
    .getByRole("alertdialog")
    .getByRole("button", { name: t("agents.key-take-back"), exact: true })
    .click();
}

/** Creates a standing rule of an agent that runs out after `days`. */
export async function createRule(
  session: ApiSession,
  scene: Pick<AgentsScene, "project" | "search">,
  agent: string,
  days: number,
): Promise<void> {
  dataOf(
    await session.client.POST("/api/v1/standing-rules", {
      body: { agent, search: scene.search, project: scene.project, fields: [], days },
    }),
  );
}

/**
 * Two agents of the administrator: Fixer, handed the first issue of the project WEB, and Sorter, with a
 * standing rule over a saved search that runs out in two days. The server is the one `prepareWeb` made.
 */
export async function agentsScene(
  server: Parameters<typeof signedInAdmin>[0],
): Promise<AgentsScene> {
  const admin = await signedInAdmin(server);
  const project = dataOf(
    await admin.client.GET("/api/v1/projects/{project}", { params: { path: { project: "WEB" } } }),
  ).project.id;
  const search = dataOf(
    await admin.client.POST("/api/v1/saved-searches", {
      body: { name: ruleSearchName, search_text: "" },
    }),
  ).id;
  scenesMade += 1;
  const suffix = scenesMade === 1 ? "" : ` ${String(scenesMade)}`;
  const names = { fixer: `Fixer${suffix}`, sorter: `Sorter${suffix}` };
  const fixer = await createAgent(admin, names.fixer);
  const sorter = await createAgent(admin, names.sorter);
  dataOf(
    await admin.client.POST("/api/v1/hand-overs", {
      body: {
        agent: fixer,
        issues: ["WEB-1"],
        note: `Please look at: ${webIssues.login}`,
        powers: [],
        fields: [],
        plan_needs_approval: false,
        accept_by_itself: false,
      },
    }),
  );
  const dispose = async (): Promise<void> => {
    await admin.client.POST("/api/v1/me/agents/stop-all");
    // The saved search goes, so the next scene's sidebar and pictures do not show it twice.
    await admin.client.DELETE("/api/v1/saved-searches/{search}", { params: { path: { search } } });
    await admin.dispose();
  };
  const scene = { admin, names, dispose, fixer, sorter, search, project };
  await createRule(admin, scene, sorter, 2);
  return scene;
}

/** Creates agents for the person of the session one after the other, so their order is the order they were made in. */
export async function createAgentsInOrder(
  session: ApiSession,
  names: readonly string[],
): Promise<void> {
  const [first, ...rest] = names;
  if (first !== undefined) {
    await createAgent(session, first);
    await createAgentsInOrder(session, rest);
  }
}

/** The administrator with one agent and nothing else (no saved search): the sidebar as low as it gets with *My agents*. */
export async function adminWithOneAgent(
  server: Parameters<typeof signedInAdmin>[0],
  name = "Sidebar helper",
): Promise<ApiSession> {
  const admin = await signedInAdmin(server);
  await createAgent(admin, name);
  return admin;
}

/**
 * Opens the window of a standing rule from the page of a saved search: on a phone what is done with
 * a search stands in the foot of its sheet *Filters*, so the sheet is opened first.
 */
export async function openRuleOfSearch(page: Page): Promise<void> {
  if (layoutOf(page) === "phone") {
    await page.getByRole("button", { name: t("search.bar.filters"), exact: true }).click();
  }
  await chooseFromMore(page, t("agents.rule-new"));
}
