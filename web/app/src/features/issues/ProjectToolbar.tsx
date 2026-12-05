import { t } from "@bugaboo/messages";
import { Button, buttonLook, part, partOf, useLayout } from "@bugaboo/ui";
import { useEffect } from "react";

import { drawsOwnLegend } from "../../shared/list-view.ts";
import { IssueLegend } from "./IssueLegend.tsx";
import { LegendButton } from "./LegendButton.tsx";
import { useLegendInTools } from "./use-legend-in-tools.ts";
import { openNewIssue, rememberProject } from "./new-issue-state.ts";

export interface ProjectToolbarProps {
  readonly shortName: string;
  /** An issue is open beside the list, which leaves the toolbar little room. */
  readonly beside: boolean;
  /** How the address shows the results (`timeline` and `map` have their own Legend). */
  readonly shownAs: string | undefined;
}

/** *New issue* for the project. */
function NewIssue({ shortName }: { readonly shortName: string }) {
  return (
    <Button
      look={buttonLook.primary}
      onPress={() => {
        openNewIssue(shortName);
      }}
    >
      {t("issues.new")}
    </Button>
  );
}

/**
 * What a phone has of the toolbar, in the row of *Filters* (it has one row of three buttons:
 * *New issue*, *Legend* and *Filters*): the search bar draws it first.
 */
export function PhoneActions({ shortName }: { readonly shortName: string }) {
  return (
    <>
      <NewIssue shortName={shortName} />
      <LegendButton />
    </>
  );
}

/**
 * The row above a project's list on a computer or a tablet: *New issue* with a *Legend* button at the end where the
 * legend of the colors has no room in the row of the view options. A phone has it in the row of its
 * search bar. The project is remembered for the next new issue.
 */
export function ProjectToolbar({ shortName, beside, shownAs }: ProjectToolbarProps) {
  const layout = useLayout();
  const legendInTools = useLegendInTools(beside);
  useEffect(() => {
    rememberProject(shortName);
  }, [shortName]);
  if (layout === "phone") {
    return null;
  }
  return (
    <div {...partOf(part.listToolbar)}>
      <NewIssue shortName={shortName} />
      {/* The timeline, the map and the board draw their own Legend. The list has it in the row of its view options; the
          calendar of a project keeps it here at the end of this row, so its head has no more lines and the month stands
          whole in a window of 800. Where it has no room, a button. */}
      {drawsOwnLegend(shownAs) ? null : legendInTools ? (
        shownAs === "calendar" ? (
          <IssueLegend />
        ) : null
      ) : (
        <LegendButton />
      )}
    </div>
  );
}

/**
 * The row above the list of the *Search* page and of a saved search on a tablet or in a low window: the *Legend*
 * button. Where the legend has room it stands in the row of the view options, and this row is not drawn. A phone has
 * the button in the row of its search bar.
 */
export function SearchToolbar() {
  const layout = useLayout();
  const legendInTools = useLegendInTools(false);
  if (layout === "phone" || legendInTools) {
    return null;
  }
  return (
    <div {...partOf(part.listToolbar)}>
      <LegendButton />
    </div>
  );
}
