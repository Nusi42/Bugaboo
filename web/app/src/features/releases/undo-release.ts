import { t } from "@bugaboo/messages";

import { askAboutConflict, conflictPromptOf } from "../../shared/editing/index.ts";
import { undoStore } from "../../shared/optimistic-undo.ts";
import {
  changeReleaseOn,
  refreshReleases,
  type Changed,
  type Release,
  type ReleaseChange,
} from "./releases.ts";

/** What *Undo* of a change of a release puts back: the members the change named, as they were. */
function backOf(before: Release, change: ReleaseChange): ReleaseChange {
  return {
    ...(change.name === undefined ? {} : { name: before.name }),
    ...(change.release_date === undefined ? {} : { release_date: before.releaseDate }),
    ...(change.state === undefined
      ? {}
      : {
          state: before.state,
          // A release that goes back to Planned after it was out gives the reason the server asks for.
          ...(before.state === "planned" ? { reason: t("releases.undo-reason") } : {}),
        }),
  };
}

/** The sentence of a change that was made: what the state became, or that the release was saved. */
function saidOf(change: ReleaseChange, name: string): string {
  if (change.state === "released") {
    return t("releases.was-released", { name });
  }
  if (change.state === "retired") {
    return t("releases.was-retired", { name });
  }
  return change.state === "planned"
    ? t("releases.was-planned", { name })
    : t("releases.was-saved", { name });
}

/**
 * Makes the opposite change on the version the first change gave. A refusal is said where the offers
 * stand; a change that somebody made since comes back as a clash and is asked over the page, *Keep
 * their change* or *Use mine*, which sends the opposite change again on the newest version.
 */
async function takeBack(
  release: Pick<Release, "id" | "project">,
  back: ReleaseChange,
  version: number,
): Promise<void> {
  const answer = await changeReleaseOn(release, version, back);
  if (!("refused" in answer)) {
    return;
  }
  const { refused } = answer;
  if ("reason" in refused) {
    undoStore.offer({ message: refused.reason });
    return;
  }
  const { conflict } = refused;
  askAboutConflict(
    await conflictPromptOf(conflict, {
      keepTheirs: () => {
        askAboutConflict(null);
        void refreshReleases();
      },
      useMine: () => {
        askAboutConflict(null);
        void takeBack(release, back, conflict.version ?? 0);
      },
    }),
  );
}

/**
 * Offers *Undo* for a change of a release that the server took (nothing for one it refused): the
 * opposite change, made on the version the answer gave (ISS-08).
 */
export function offerUndoOfChange(before: Release, change: ReleaseChange, changed: Changed): void {
  if (!("release" in changed)) {
    return;
  }
  const { release } = changed;
  undoStore.offer({
    message: saidOf(change, release.name),
    undo: () => {
      void takeBack(release, backOf(before, change), release.version);
    },
  });
}
