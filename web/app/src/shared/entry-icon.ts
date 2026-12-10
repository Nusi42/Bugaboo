import type { Schema } from "@bugaboo/api-client";
import { iconName, type IconName } from "@bugaboo/ui";

/** The icon of each kind of entry of the documents: a folder, a page or a file (the one place that says so). */
export const entryIcon: Readonly<Record<Schema<"EntryKind">, IconName>> = {
  folder: iconName.folder,
  page: iconName.page,
  file: iconName.file,
};
