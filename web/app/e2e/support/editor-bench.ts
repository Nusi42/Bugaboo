/**
 * The page editor alone in a real browser (DOC-01, DOC-04, SEC-RICHTEXT): the bench of
 * `e2e/editor-bench/` is built once per worker with Vite into the folder's `.work/`, and served on
 * the origin of the worker's server with that server's content security policy, so the editor runs
 * under the same Trusted Types and script rules as the app. The screen of a page (the documents)
 * shows the same editor; these tests need no page of documents to exist.
 */
import { readFile } from "node:fs/promises";
import { extname, join } from "node:path";

import { expect, type Page } from "@playwright/test";
import react from "@vitejs/plugin-react";
import { build } from "vite";

import { repoRoot } from "../../../tooling/ports.ts";
import { ANSWER_EVENT, TEXT_OUTPUT } from "../editor-bench/bench.ts";

/** Where the bench is served on the origin of the server. */
const BENCH_PATH = "/editor-bench/";
/** The folder of the bench's source. */
const SOURCE = join(repoRoot, "web/app/e2e/editor-bench");
/** The kinds of the files the build writes. */
const KINDS: Readonly<Record<string, string>> = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript",
  ".css": "text/css",
  ".wasm": "application/wasm",
};
const CSP = "content-security-policy";

const built = new Map<number, Promise<string>>();

/** Builds the bench for one worker, once; gives the folder it was written to. */
function buildBench(worker: number): Promise<string> {
  let folder = built.get(worker);
  if (folder === undefined) {
    const outDir = join(repoRoot, ".work/editor-bench", String(worker));
    folder = build({
      root: SOURCE,
      base: BENCH_PATH,
      logLevel: "warn",
      configFile: false,
      plugins: [react()],
      build: { outDir, emptyOutDir: true, target: "es2024" },
    }).then(() => outDir);
    built.set(worker, folder);
  }
  return folder;
}

/** What the bench starts with. */
export interface BenchStart {
  /** The Markdown of the page. */
  readonly text: string;
  /** The theme (`data-look`). */
  readonly look?: string;
  /** The answers about chips: the facts of each ID the reader may see. */
  readonly chips?: Readonly<Record<string, unknown>>;
}

/** Opens the bench on the server of the worker, under its content security policy. */
export async function openBench(page: Page, worker: number, start: BenchStart): Promise<void> {
  const folder = await buildBench(worker);
  const policy = (await page.request.get("/")).headers()[CSP] ?? "";
  expect(policy).toContain("require-trusted-types-for");
  await page.route(`**${BENCH_PATH}**`, async (route) => {
    const path = new URL(route.request().url()).pathname.slice(BENCH_PATH.length) || "index.html";
    const body = await readFile(join(folder, path));
    await route.fulfill({
      body,
      contentType: KINDS[extname(path)] ?? "application/octet-stream",
      headers: { [CSP]: policy },
    });
  });
  const address = new URLSearchParams({
    text: start.text,
    look: start.look ?? "daylight",
    chips: JSON.stringify(start.chips ?? {}),
  });
  await page.goto(`${BENCH_PATH}index.html?${address.toString()}`);
}

/** The Markdown the editor gave last. */
export async function benchText(page: Page): Promise<string> {
  return (await page.locator(`#${TEXT_OUTPUT}`).textContent()) ?? "";
}

/** Lets the answers about chips come. */
export async function answerChips(page: Page): Promise<void> {
  await page.evaluate((event) => {
    document.dispatchEvent(new Event(event));
  }, ANSWER_EVENT);
}
