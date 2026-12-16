import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterAll, describe, expect, it, vi } from "vitest";

import { newBook } from "./book.ts";
import { keepBackup } from "./leaving.ts";
import { parseOptions, QUIET_SECONDS } from "./options.ts";
import { pick, randomFrom } from "./random.ts";
import { stopAndKeepLog } from "./server-log.ts";

/** Where the run puts what is read after it, which every run must say. */
const where = [
  "--data-dir",
  "data",
  "--book",
  "book.json",
  "--backup-copy",
  "middle.backup",
  "--server-log",
  "server.log",
];

/** The same places, as the options name them. */
const places = {
  dataDir: "data",
  bookFile: "book.json",
  backupCopy: "middle.backup",
  serverLog: "server.log",
};

describe("test_concurrent the driver of the load run reads its options", () => {
  it("runs ten people for two minutes on SQLite unless told otherwise", () => {
    expect(parseOptions(where)).toEqual({
      people: 10,
      seconds: 120,
      database: "sqlite",
      seed: 42,
      ...places,
    });
    expect(
      parseOptions(["--people", "4", "--seconds", "200", "--database", "postgres", ...where]),
    ).toEqual({
      people: 4,
      seconds: 200,
      database: "postgres",
      seed: 42,
      ...places,
    });
  });

  it("refuses a run in which the locks cannot be seen to run out, and a wrong database", () => {
    expect(() => parseOptions(["--seconds", String(QUIET_SECONDS), ...where])).toThrow(/at least/u);
    expect(() => parseOptions(["--database", "oracle", ...where])).toThrow(/sqlite or postgres/u);
    expect(() => parseOptions(["--people", "0", ...where])).toThrow(/whole number/u);
  });

  it("refuses a run that does not say where what is read after it goes", () => {
    expect(() => parseOptions([])).toThrow(/--data-dir needs a value/u);
    expect(() => parseOptions(["--data-dir", "data"])).toThrow(/--book needs a value/u);
    expect(() => parseOptions(where.slice(0, 4))).toThrow(/--backup-copy needs a value/u);
    expect(() => parseOptions(where.slice(0, 6))).toThrow(/--server-log needs a value/u);
  });
});

describe("test_concurrent the run keeps its own copy of the backup made at its middle", () => {
  const folder = mkdtempSync(join(tmpdir(), "bugaboo-load-test-"));

  afterAll(() => {
    rmSync(folder, { recursive: true, force: true });
  });

  it("still has the backup after it was deleted from the data folder", async () => {
    const made = join(folder, "data", "made");
    const copy = join(folder, "middle.backup");
    mkdirSync(made, { recursive: true });
    writeFileSync(join(made, "a.backup"), "what the backup holds");
    await keepBackup(join(folder, "data"), "a.backup", copy);
    rmSync(join(made, "a.backup"));
    expect(readFileSync(copy, "utf8")).toBe("what the backup holds");
  });
});

/** A server that said something and stops as it should, or does not. */
const speaking = { output: () => "what the server said", stop: () => Promise.resolve() };
const stuck = { ...speaking, stop: () => Promise.reject(new Error("it does not stop")) };

describe("test_concurrent the log of the server is kept whatever happened", () => {
  const folder = mkdtempSync(join(tmpdir(), "bugaboo-load-log-"));
  const log = join(folder, "server.log");

  afterAll(() => {
    rmSync(folder, { recursive: true, force: true });
  });

  it("is written when the server does not stop, and the failure is told", async () => {
    await expect(stopAndKeepLog(stuck, log)).rejects.toThrow("it does not stop");
    expect(readFileSync(log, "utf8")).toBe("what the server said");
  });

  it("fails nothing when it cannot be written", async () => {
    const told = vi.spyOn(process.stderr, "write").mockReturnValue(true);
    await expect(
      stopAndKeepLog(speaking, join(folder, "missing", "server.log")),
    ).resolves.toBeUndefined();
    expect(told).toHaveBeenCalledOnce();
    told.mockRestore();
  });
});

/** Five choices from 0 up to 100. */
const run = (next: () => number) => Array.from({ length: 5 }, () => pick(next, 100));

describe("test_concurrent the same seed makes the same choices", () => {
  it("repeats for one seed, differs for another, and stays below the limit", () => {
    const first = randomFrom(7);
    const again = randomFrom(7);
    const other = randomFrom(8);
    expect(run(first)).toEqual(run(again));
    expect(run(randomFrom(7))).not.toEqual(run(other));
    expect(Math.max(...run(randomFrom(1)))).toBeLessThan(100);
    expect(Math.min(...run(randomFrom(1)))).toBeGreaterThanOrEqual(0);
  });
});

describe("test_concurrent the book of a run is what the people wrote", () => {
  it("holds every note in the file for bb-load-check and counts them for the summary", () => {
    const issue = { id: "00000000-0000-4000-8000-000000000001", key: "LOAD-1" };
    const book = newBook();
    book.kept({ key: "LOAD-1", version: 2 });
    book.kept({ key: "LOAD-1", version: 3, text: "A text that was kept" });
    book.kept({ key: "LOAD-1", version: 4, title: "A title", status: "in-progress" });
    book.comment("LOAD-1");
    book.fileAdded("LOAD-1");
    book.guest("00000000-0000-4000-8000-000000000004");
    book.hiddenFromGuests("00000000-0000-4000-8000-000000000005");
    book.seen({ person: 1, key: "LOAD-1", version: 2 });
    book.drafted({
      holder: "00000000-0000-4000-8000-000000000002",
      key: "LOAD-1",
      text: "A text that was refused",
      ending: "refused",
      found_as_draft: true,
    });
    book.drafted({
      holder: "00000000-0000-4000-8000-000000000003",
      key: "LOAD-1",
      text: "A text that was left behind",
      ending: "vanished",
    });
    const file = book.file([issue]);
    expect(file.issues).toEqual([issue]);
    expect(file.kept.map((note) => note.version)).toEqual([2, 3, 4]);
    expect(file.kept[2]).toMatchObject({ title: "A title", status: "in-progress" });
    expect(file.comments).toEqual(["LOAD-1"]);
    expect(file.files).toEqual(["LOAD-1"]);
    expect(file.guests).toEqual(["00000000-0000-4000-8000-000000000004"]);
    expect(file.hidden_from_guests).toEqual(["00000000-0000-4000-8000-000000000005"]);
    expect(file.seen).toHaveLength(1);
    expect(file.drafted.map((note) => note.ending)).toEqual(["refused", "vanished"]);
    expect(file.broken).toEqual([]);
    expect(book.counts()).toMatchObject({
      kept: 3,
      comments: 1,
      files: 1,
      refused: 1,
      vanished: 1,
    });
  });
});

describe("test_concurrent the book of a run holds the searches", () => {
  it("holds the searches in the file and counts them", () => {
    const book = newBook();
    book.searched({
      holder: "00000000-0000-4000-8000-000000000002",
      query: "",
      everything: true,
      reads_hidden: false,
      found: ["LOAD-1"],
      more: false,
      count: 1,
    });
    expect(book.file([]).searched).toHaveLength(1);
    expect(book.counts()).toMatchObject({ searches: 1 });
  });
});

describe("test_concurrent_ai_30 the book of a run keeps what the agents did", () => {
  it("writes the agents, the hand-overs, the races and the lost access into the file", () => {
    const book = newBook();
    book.agent({ agent: "a1", person: "p1" });
    book.handed({ agent: "a1", key: "LOAD-9" });
    book.raced({ key: "LOAD-9", askers: ["a1", "a2"], winners: ["a1"] });
    book.lost({ agent: "a2", person: "p2", kept_after: 0 });
    const file = book.file([]);
    expect(file.agents).toEqual([{ agent: "a1", person: "p1" }]);
    expect(file.handed).toEqual([{ agent: "a1", key: "LOAD-9" }]);
    expect(file.races?.[0]?.winners).toEqual(["a1"]);
    expect(file.lost?.[0]?.kept_after).toBe(0);
  });
});
