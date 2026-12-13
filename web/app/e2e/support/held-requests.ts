import type { Page, Request } from "@playwright/test";

import { refusal } from "./answers.ts";

// Requests that a test holds on their way, to look at the page while they are not answered yet.

/** A request that waits for the test to let it go, and the count of the requests that came. */
export interface Held {
  /** Settles once a request has come and is held. */
  readonly reached: Promise<void>;
  /** Lets the held requests go on to the server. */
  readonly release: () => void;
  /** How many requests came. */
  readonly count: () => number;
}

/** Holds every request that `matches` tells of, from now on, until `release`. */
async function holdRequests(
  page: Page,
  pattern: string,
  matches: (method: string) => boolean,
): Promise<Held> {
  const arrived = Promise.withResolvers<void>();
  const released = Promise.withResolvers<void>();
  let came = 0;
  await page.route(pattern, async (route) => {
    if (matches(route.request().method())) {
      came += 1;
      arrived.resolve();
      await released.promise;
    }
    await route.continue();
  });
  return { reached: arrived.promise, release: released.resolve, count: () => came };
}

/** Holds the parts of an upload on their way to the server. */
export function holdUploadParts(page: Page): Promise<Held> {
  return holdRequests(page, "**/api/v1/uploads/*", (method) => method === "PUT");
}

/** Holds the save of a *Restricted* window on its way to the server. */
export function holdRestrictionSave(page: Page): Promise<Held> {
  return holdRequests(page, "**/documents/*/restriction", (method) => method === "PUT");
}

/** Leaves the page alone for a moment, so a request it should not make has time to show. */
export async function settle(page: Page, milliseconds: number): Promise<void> {
  await page.evaluate(
    (ms) =>
      new Promise<void>((done) => {
        setTimeout(done, ms);
      }),
    milliseconds,
  );
}

/** Settles when the server has answered the page's call to throw an unfinished upload away. */
export function waitForUploadDropped(page: Page): Promise<unknown> {
  return page.waitForResponse(
    (response) =>
      response.request().method() === "DELETE" && response.url().includes("/api/v1/uploads/"),
  );
}

/** Holds the start of an upload, which makes the upload and says its ID, on its way to the server. */
export function holdUploadStart(page: Page): Promise<Held> {
  return holdRequests(page, "**/documents/uploads", (method) => method === "POST");
}

/** Holds the finish of an upload, which makes the version, on its way to the server. */
export function holdUploadFinish(page: Page): Promise<Held> {
  return holdRequests(page, "**/document-uploads/*/finish", (method) => method === "POST");
}

/** The addresses of the requests that failed on their way, for example because the page gave up on them. */
export function failedRequests(page: Page): string[] {
  const failed: string[] = [];
  page.on("requestfailed", (request: Readonly<Pick<Request, "url">>) => {
    failed.push(request.url());
  });
  return failed;
}

/** Makes the save of a *Restricted* window fail with a refusal, as when the person has lost the right meanwhile. */
export async function failRestrictionSave(page: Page): Promise<void> {
  await page.route("**/documents/*/restriction", async (route) => {
    await (route.request().method() === "PUT"
      ? route.fulfill(refusal(403, "access.forbidden"))
      : route.continue());
  });
}
