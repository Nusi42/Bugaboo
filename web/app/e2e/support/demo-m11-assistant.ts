import { dataOf } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { expect, type Page } from "@playwright/test";

import { signInThroughApi } from "./accounts.ts";
import { ask, assistantPanel, openAssistant, proposalCard } from "./assistant.ts";
import {
  ada,
  ana,
  documentOf,
  forget,
  good,
  lea,
  openDocumentAt,
  plan,
  type Instance,
  views,
} from "./demo-m11-common.ts";
import { startFakeModel, type FakeModel } from "./fake-model.ts";
import { signIn } from "./flows.ts";

// Step 9 of the exit demo of M11 (`m11-exit-demo.spec.ts`): Ana asks how a release is made; the
// assistant searches the documents, reads *Release checklist* and names it under what it read. Asked
// for the word that stands only in the wireframes, whose folder is kept from the assistant, it is given
// nothing of them. Lea has the assistant write a page: its preview first, then the page, marked
// *Written with the assistant*. The model is the fake of this computer, which says what the step
// scripts; what the tools gave it is in what it was sent.

/** The page Lea has the assistant write. */
const WRITTEN = "Release notes of 2.5";

/** Ada points the assistant at the fake model and switches AI on. */
async function setUpTheFake(server: Instance, model: FakeModel): Promise<void> {
  const session = await signInThroughApi(server, ada());
  dataOf(
    await session.client.PUT("/api/v1/ai", {
      body: {
        provider: "openai-compatible",
        address: model.address,
        model: "fake-model",
        enabled: true,
        password: ada().password,
      },
    }),
  );
  await session.dispose();
}

/** Opens *Login flow* and the panel of the assistant on it. */
async function openTheAssistantOnLoginFlow(page: Page, server: Instance): Promise<void> {
  const flow = plan.page;
  const id = await documentOf(server, flow.project, flow.folder, flow.name);
  await openDocumentAt(page, flow.project, id, flow.name);
  await openAssistant(page);
}

/** Ana asks how a release is made, and the answer names the page it read. */
async function anaAsksHowAReleaseIsMade(
  page: Page,
  server: Instance,
  model: FakeModel,
): Promise<void> {
  const made = plan.readyMade;
  const checklist = await documentOf(server, made.project, made.folder, made.name);
  model.will(
    { tool: "search_documents", arguments: { words: "release", project: made.project } },
    { tool: "get_document", arguments: { project: made.project, document: checklist } },
    { text: "Follow the release checklist: tag the release, then publish the notes." },
  );
  await signIn(page, ana());
  await openTheAssistantOnLoginFlow(page, server);
  await ask(page, "How is a release made?");
  const read = assistantPanel(page).getByRole("list", { name: t("assistant.read") });
  await expect(read.getByRole("link", { name: made.name, exact: true })).toBeVisible();
  await good(page, "09-a-the-answer-names-the-page-it-read");
}

/** Ana asks for the word of the wireframes: the tools give the model nothing of the restricted folder. */
async function nothingOfTheRestrictedFolder(page: Page, model: FakeModel): Promise<void> {
  const said = "No document I can read holds that word.";
  const before = model.sent().length;
  model.will(
    { tool: "search_documents", arguments: { words: plan.insideOnly, project: views.project } },
    { text: said },
  );
  await ask(page, `Which document mentions the ${plan.insideOnly}?`);
  await expect(assistantPanel(page).getByText(said)).toBeVisible();
  const sent = model.sent().slice(before).join("\n");
  expect(sent).not.toContain(plan.locked.file);
}

/** Lea has the assistant write a page: the preview first, then the page with its mark. */
async function leaHasTheAssistantWriteAPage(
  page: Page,
  server: Instance,
  model: FakeModel,
): Promise<void> {
  const folder = await documentOf(server, views.project, null, plan.page.folder);
  model.will(
    {
      tool: "create_page",
      arguments: {
        project: views.project,
        folder,
        title: WRITTEN,
        text: "## New\n\nSigning in with a passkey comes first.\n",
      },
    },
    { text: "Here is the page, for you to look at first." },
  );
  await forget(page);
  await signIn(page, lea());
  await openTheAssistantOnLoginFlow(page, server);
  await ask(page, "Write the release notes of 2.5 as a page.");
  const card = proposalCard(page);
  await expect(card).toBeVisible();
  await expect(card).toContainText(WRITTEN);
  await good(page, "09-b-the-preview-of-the-page");
  await card.getByRole("button", { name: t("assistant.card.apply") }).click();
  await expect(card.getByText(t("assistant.card.saved"))).toBeVisible();
  const id = await documentOf(server, views.project, plan.page.folder, WRITTEN);
  await openDocumentAt(page, views.project, id, WRITTEN);
  await expect(page.getByText(t("written-by.assistant")).first()).toBeVisible();
  await good(page, "09-c-written-with-the-assistant");
}

/** Step 9: the assistant answers from the handbook, never from a restricted folder, and writes a page. */
export async function theAssistantAnswersFromTheHandbook(
  page: Page,
  server: Instance,
): Promise<void> {
  const model = await startFakeModel();
  await setUpTheFake(server, model);
  await anaAsksHowAReleaseIsMade(page, server, model);
  await nothingOfTheRestrictedFolder(page, model);
  await leaHasTheAssistantWriteAPage(page, server, model);
  await model.close();
}
