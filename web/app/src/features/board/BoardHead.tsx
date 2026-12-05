import { InPaneHead, paneHeadSlot } from "@bugaboo/ui";

import { BoardTools, type BoardToolsProps } from "./BoardTools.tsx";

/**
 * The head of the pane of a board: its tools, with the one Legend of the page at their end (the colors of the rows
 * and the edges of the priorities, as the list and the timeline have them). A phone has the Legend in the row of its
 * search bar.
 */
export function BoardHead(props: BoardToolsProps) {
  return (
    <InPaneHead slot={paneHeadSlot.view}>
      <BoardTools {...props} />
    </InPaneHead>
  );
}
