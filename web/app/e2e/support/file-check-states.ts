import type { Route } from "@playwright/test";

// What the read of a file of the documents says while its virus check waits or held it back (ATT-05, ADR-0052). The
// server of the tests has no scanner, so the tests answer as a server whose check is on would.

/** The members of the file of a document that a server whose check is on answers while the file waits. */
export const WAITING = {
  check: "waiting",
  given: false,
  preview: "pending",
  preview_url: null,
} as const;

/** The members of a file the check held back. */
export const HELD_BACK = {
  check: "held-back",
  given: false,
  preview: "without",
  preview_url: null,
} as const;

/** Answers the read of the file as if its check stood where `state()` says. */
export async function answerChecked(route: Route, state: () => object | undefined): Promise<void> {
  const answer = await route.fetch();
  const body: unknown = await answer.json();
  const file = body !== null && typeof body === "object" && "file" in body ? body.file : undefined;
  const wanted = state();
  await route.fulfill({
    response: answer,
    json:
      wanted === undefined
        ? body
        : Object.assign({}, body, { file: Object.assign({}, file, wanted) }),
  });
}
