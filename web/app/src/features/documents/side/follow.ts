import { t } from "@bugaboo/messages";
import { useState } from "react";

import { api } from "../../../shared/api.ts";
import { refreshDocuments } from "../../../shared/document-keys.ts";
import { messageOf } from "../../../shared/errors.ts";
import type { DocumentShown } from "../documents.ts";

/** Following a page or file (ISS-07, UX §4.8): whether the person does, and the way to turn it round. */
export interface DocumentFollow {
  /** Nothing for a folder, which nobody follows. */
  readonly following: boolean | undefined;
  /** *Follow* or *Stop following*. */
  readonly label: string;
  /** The short word of the bar of a phone: *Follow* or *Following* (UX §4.8). */
  readonly barLabel: string;
  readonly pending: boolean;
  readonly problem: string | undefined;
  readonly turn: () => void;
}

/**
 * The person's choice to follow a page or file: told of each new version, rename and move, as for an issue. The maker
 * of a page follows it from the start.
 */
export function useDocumentFollow(item: DocumentShown): DocumentFollow {
  const [pending, setPending] = useState(false);
  const [problem, setProblem] = useState<string | undefined>();
  const following = item.following ?? undefined;
  const params = {
    params: { path: { project: item.project.short_name, document: item.id } },
  } as const;
  const path = "/api/v1/projects/{project}/documents/{document}/follow";
  return {
    following,
    label: following === true ? t("documents.stop-following") : t("documents.follow"),
    barLabel: following === true ? t("documents.following") : t("documents.follow"),
    pending,
    problem,
    turn: () => {
      setPending(true);
      (following === true ? api.client.DELETE(path, params) : api.client.PUT(path, params))
        .then(refreshDocuments)
        .then(
          () => {
            setPending(false);
            setProblem(undefined);
          },
          (error: unknown) => {
            setPending(false);
            setProblem(messageOf(error));
          },
        );
    },
  };
}
