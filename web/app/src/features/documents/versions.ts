import { t } from "@bugaboo/messages";

import { api } from "../../shared/api.ts";
import { formatDateTime } from "../../shared/format.ts";
import { personName, someoneName } from "../../shared/person.ts";
import { type VersionItem } from "./reads.ts";
import { refreshDocuments } from "../../shared/document-keys.ts";

/** Who saved a version and when, in the words of the line under its number. */
export function savedText(version: VersionItem): string {
  const { author, saved_at: savedAt } = version;
  // The name opens the line, so it is the one for the start of a sentence (a role is "Team member", not "someone").
  const who = author === undefined || author === null ? someoneName("start") : personName(author);
  return savedAt === undefined || savedAt === null
    ? who
    : t("documents.version-saved", { who, when: formatDateTime(savedAt) });
}

/** *Delete this version*: one older version goes for good, after a question. */
export function useDeleteVersion() {
  return api.query.useMutation(
    "delete",
    "/api/v1/projects/{project}/documents/{document}/versions/{number}",
    {
      onSettled: () => {
        void refreshDocuments();
      },
    },
  );
}
