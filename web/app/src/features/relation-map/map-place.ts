import type { Schema } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { useMemo } from "react";

import { issueAddress, issueMapAddress } from "../../shared/paths.ts";
import { usePageTitle } from "../../shared/use-page.ts";
import { useProject, useProjectTrail } from "../projects/index.ts";
import type { TrailStep } from "../shell/index.ts";

/** Where the map of an issue stands: its title, and the way back to its issue. */
export interface MapPlace {
  /** The readable ID of the start. */
  readonly key: string;
  readonly title: string;
  readonly back: { readonly href: string; readonly label: string };
}

/**
 * The place of the map of an issue (UX §4.15): its title in the tab, and where you are in the top bar, as on the
 * issue: the projects above it, the project, the issue, then the map. The start is the one the answer names (an issue
 * that moved to another project has its key now); until it is read, the one of the address.
 */
export function useMapPlace(start: Schema<"IssueRef"> | undefined, address: string): MapPlace {
  const key = start?.readable_id ?? address;
  const title = t("relation-map.title", { key });
  usePageTitle(title);
  const project = useProject(start?.project.short_name);
  const last = useMemo(
    (): readonly TrailStep[] => [
      { label: key, href: issueAddress(key), issueId: true },
      { label: t("relation-map.place"), href: issueMapAddress(key) },
    ],
    [key],
  );
  useProjectTrail(project.isPlaceholderData ? undefined : project.data, last);
  return { key, title, back: { href: issueAddress(key), label: t("relation-map.back", { key }) } };
}
