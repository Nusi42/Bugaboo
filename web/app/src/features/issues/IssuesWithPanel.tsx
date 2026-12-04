import { t } from "@bugaboo/messages";
import { Card, cardLook, PaneWithHead, paneLook, partOf, part, useLayout } from "@bugaboo/ui";
import { useLowWindow } from "@bugaboo/ui/layout";

import type { HistoryStep, SearchState } from "../../shared/search-address.ts";

import { OpenIssue } from "./OpenIssue.tsx";
import { useOpenIssuesIn } from "./open-in.ts";
import { ProjectList, type ListedProject } from "./ProjectList.tsx";
import { ProjectToolbar } from "./ProjectToolbar.tsx";
import { useIssueOnPhone } from "./use-issue-on-phone.ts";
import { useSelection } from "./use-selection.ts";

export interface IssuesWithPanelProps {
  readonly project: ListedProject;
  /** What the address says about the search and how its results are shown. */
  readonly state: SearchState;
  readonly onState: (state: SearchState, step: HistoryStep) => void;
  /** Opens an issue in the focus view. */
  readonly onFocus: (key: string) => void;
  /** Closes the side panel. */
  readonly onClose: () => void;
}

/**
 * Where the tools of the list stand. On a computer the toolbar, the search bar and the options of the list fold over its
 * rows; in a low window of a computer *New issue* and *Legend* stand at the end of the line of the heading, so the room
 * over the list goes to its rows (UX §6.5).
 */
function useToolsPlace(): { readonly folds: boolean; readonly onTitleLine: boolean } {
  const folds = useLayout() === "computer";
  const low = useLowWindow();
  return { folds, onTitleLine: folds && low };
}

/** The list of a project and, beside it, the issue that is open in the side panel. */
export function IssuesWithPanel({
  project,
  state,
  onState,
  onFocus,
  onClose,
}: IssuesWithPanelProps) {
  const openIn = useOpenIssuesIn();
  const { open } = state;
  const selection = useSelection();
  const toPage = useIssueOnPhone(state);
  const { folds, onTitleLine } = useToolsPlace();
  if (toPage) {
    return null;
  }
  const toolbar = (
    <ProjectToolbar
      shortName={project.shortName}
      beside={open !== undefined}
      shownAs={state.view}
    />
  );
  return (
    <Card
      heading={t("issues.page-title", { project: project.name })}
      level={1}
      look={cardLook.openOnPhone}
      actions={onTitleLine ? toolbar : undefined}
    >
      <div {...partOf(part.listEditor)}>
        <div {...partOf(part.listEditorList)}>
          <PaneWithHead
            look={folds ? paneLook.folds : paneLook.still}
            unfold={t("common.show-tools")}
            head={onTitleLine ? null : toolbar}
          >
            <ProjectList
              project={project}
              state={state}
              onState={onState}
              openIn={openIn}
              selection={selection}
            />
          </PaneWithHead>
        </div>
        {open === undefined ? null : <OpenIssue open={open} onFocus={onFocus} onClose={onClose} />}
      </div>
    </Card>
  );
}
