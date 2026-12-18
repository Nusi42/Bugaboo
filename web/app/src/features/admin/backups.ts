import type { Schema } from "@bugaboo/api-client";
import { isMessageKey, t, tFrom, type MessageKey } from "@bugaboo/messages";
import type { SaveState } from "@bugaboo/ui";
import { useQuery } from "@tanstack/react-query";

import { api } from "../../shared/api.ts";
import { personNameInside, someoneName } from "../../shared/person.ts";
import { userDocsAddress } from "../../shared/user-docs.ts";

type File = Schema<"BackupFileBody">;
type Run = Schema<"BackupRunBody">;
export type Backups = Schema<"BackupsBody">;
/** A backup asked for with *Create a backup now* that is not made yet. */
export type Asked = Schema<"AskedBackupBody">;

/** How often the page asks again while a backup is being made: the server makes it within seconds to minutes. */
const RUNNING_READ_MS = 2000;

/** Who or what made a backup, in the words the server records, plus the two cases it does not record. */
export type Maker =
  | "schedule"
  | "person"
  | "command-line"
  | "upgrade"
  | "before-restore"
  | "unknown";

/** The sentence part for each maker but a person, who is named (the words are in the catalog). */
const makerMessages: Readonly<Record<Exclude<Maker, "person">, MessageKey>> = {
  schedule: "backup-page.maker.daily",
  "command-line": "backup-page.maker.command-line",
  upgrade: "backup-page.maker.upgrade",
  "before-restore": "backup-page.maker.before-restore",
  unknown: "backup-page.maker.unknown",
};

/** The makers the server records for a backup it made (`BackupMaker::code`). */
const recorded = ["schedule", "person", "command-line", "upgrade"] as const;

/** The event of a record that a backup was made, as opposed to restored. */
const MADE = "made";

/** The record that a backup was created, if there is one: a file copied in by hand has none. */
function recordOf(file: File, runs: readonly Run[]): Run | undefined {
  return runs.find((run) => run.event === MADE && run.name === file.name);
}

/**
 * Who made a backup: a backup a restore made of what was there before says so; otherwise the record
 * of the backup with the same name. A file without a record (copied in by hand) has an unknown maker.
 */
export function makerOf(file: File, runs: readonly Run[]): Maker {
  if (file.before_restore) {
    return "before-restore";
  }
  const record = recordOf(file, runs);
  return recorded.find((maker) => maker === record?.maker) ?? "unknown";
}

/** One row of the list of backups. */
export interface BackupRow {
  readonly name: string;
  readonly moment: string;
  readonly size: number;
  readonly maker: Maker;
  /** The person who created it, as the viewer may see them, when a person did. */
  readonly person: Schema<"PersonRef"> | null;
}

/** The rows of the list, in the order of the server: newest first. */
export function backupRows(backups: Backups): readonly BackupRow[] {
  return backups.files.map((file) => ({
    person: recordOf(file, backups.runs)?.person ?? null,
    name: file.name,
    moment: file.moment,
    size: file.size,
    maker: makerOf(file, backups.runs),
  }));
}

/** The backup the command to restore is written for: the one chosen while it is in the list, else the newest. */
export function chosenName(rows: readonly BackupRow[], chosen: string | null): string | undefined {
  return rows.find((row) => row.name === chosen)?.name ?? rows[0]?.name;
}

/** The command that restores a backup (one message, so the words are written once). */
export function restoreCommand(name: string): string {
  return t("backup-page.restore-command", { name });
}

/** The query of the list of backups. */
export function backupsOptions() {
  return api.query.queryOptions("get", "/api/v1/admin/backups");
}

/** Whether a backup that was asked for is being made. */
export function isRunning(asked: Asked | null | undefined): boolean {
  return asked?.status === "running";
}

/**
 * The list of backups, read again every few seconds while a backup that was asked for is being made, so the page
 * shows it as soon as it is there; then it stops asking.
 */
export function useBackups() {
  return useQuery({
    ...backupsOptions(),
    refetchInterval: (query: Readonly<{ state: Readonly<{ data: Backups | undefined }> }>) =>
      isRunning(query.state.data?.asked) ? RUNNING_READ_MS : false,
  });
}

/** Where the ask of *Create a backup now* stands in this page. */
export interface AskState {
  readonly isPending: boolean;
  readonly isError: boolean;
  readonly isSuccess: boolean;
}

/**
 * What the words beside *Create a backup now* say: creating while the ask is sent or the server makes the backup,
 * not created when the ask was refused or the backup failed, created when this page asked and the backup is there.
 */
export function createState(asked: Asked | null, ask: AskState): SaveState {
  if (ask.isPending || isRunning(asked)) {
    return "saving";
  }
  if (ask.isError || asked?.status === "failed") {
    return "not-saved";
  }
  return ask.isSuccess ? "saved" : "idle";
}

/**
 * Why the backup asked for failed, in words: the message the server names when the person can do something about it
 * (no room on the disk), or that it failed; `null` while it runs or when none failed.
 */
export function failedWords(asked: Asked | null): string | null {
  if (asked?.status !== "failed") {
    return null;
  }
  // A message this version of the app does not know says that it failed, as one the server does not name.
  const why = asked.failure_message_key;
  return why !== null && why !== undefined && isMessageKey(why)
    ? tFrom(why, {})
    : t("backup-page.failed");
}

/** The step-by-step page of the user docs for a restore. */
export const RESTORE_DOCS = userDocsAddress("install/backups.md#restore-a-backup");

/** Who created a backup, in words: a person by the name the viewer may see them under, else the maker. */
export function makerText(row: Readonly<BackupRow>): string {
  if (row.maker === "person") {
    const who = row.person === null ? someoneName("inside") : personNameInside(row.person);
    return t("backup-page.maker.person", { who });
  }
  return t(makerMessages[row.maker]);
}
