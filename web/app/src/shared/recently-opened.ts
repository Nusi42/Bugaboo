import type { Schema } from "@bugaboo/api-client";
import { iconName, type IconName } from "@bugaboo/ui";
import { useEffect } from "react";

import { api } from "./api.ts";
import { documentAddress } from "./document-address.ts";
import { entryIcon } from "./entry-icon.ts";
import { issueAddress } from "./paths.ts";
import { queryClient } from "./query-client.ts";

/** The issues and documents the person opened last that they may still see, the newest first, at most ten. */
export function useRecentlyOpened() {
  return api.query.useQuery("get", "/api/v1/me/recently-opened");
}

/** What the screen tells the server it opened: an issue by its key, or a document by its address and project. */
export interface Opened {
  readonly kind: Schema<"OpenedKind">;
  readonly target: string;
  readonly project?: string;
}

/** The list is read again after an open, so *Home* and quick search show it at once. */
function refreshRecentlyOpened(): void {
  void queryClient.invalidateQueries({
    queryKey: api.query.queryOptions("get", "/api/v1/me/recently-opened").queryKey,
  });
}

/**
 * Says to the server, once for each issue or document that stays open, that the person opened it (CFG-03): a read of
 * the thing records nothing, so the screen that shows it says so. Nothing is said while there is nothing open yet.
 */
export function useRecordOpen(opened: Opened | undefined): void {
  const record = api.query.useMutation("put", "/api/v1/me/recently-opened", {
    onSettled: refreshRecentlyOpened,
  });
  const { mutate } = record;
  const kind = opened?.kind;
  const target = opened?.target;
  const project = opened?.project;
  useEffect(() => {
    if (kind === undefined || target === undefined) {
      return;
    }
    mutate({
      body: project === undefined ? { kind, target } : { kind, target, project },
    });
  }, [kind, target, project, mutate]);
}

/** How one item of the list shows: what names it, its icon, where it opens and the quiet words after its name. */
export interface OpenedLook {
  readonly key: string;
  readonly icon: IconName;
  readonly path: string;
  readonly place: string;
}

/** The look of an item of the list: an issue shows its key, a document its project; a file has the icon of a file. */
export function openedLook(item: Schema<"OpenedItem">): OpenedLook {
  const key = [item.kind, item.short_name, item.id].join("/");
  if (item.kind === "issue") {
    return {
      key,
      icon: iconName.issues,
      path: issueAddress(item.id),
      place: item.id,
    };
  }
  return {
    key,
    icon: entryIcon[item.document ?? "page"],
    path: documentAddress(item.short_name, item.id, item.name),
    place: item.short_name,
  };
}
