import { useHoldWhileReading } from "@bugaboo/ui";
import { useState } from "react";

import { dragKinds } from "../../shared/drag-kinds.ts";
import { BoxContent } from "./BoxContent.tsx";
import { BoxFrame } from "./BoxFrame.tsx";
import { BoxMenu } from "./BoxMenu.tsx";
import { boxKind, shownBy, useBoxAnswer, type Box, type Dashboard } from "./dashboards.ts";
import type { GridControls } from "./use-grid-placing.ts";

export interface GridBoxProps {
  readonly dashboard: Dashboard;
  readonly box: Box;
  readonly at: number;
  readonly changing: boolean;
  readonly grid: GridControls;
  readonly onChangeBox: (box: Box) => void;
}

/**
 * Whether a box is held at the height of its first read. *My timer* is not: it is the person's own controls and its
 * content comes from reads of its own (the timer, the work day), after the read of the box. What they do in it (start
 * the work day) grows it, and a hold would cut its buttons off; the boxes under it move with it, as the sidebar of a
 * computer does.
 */
function isHeld(box: Box): boolean {
  return box.kind !== boxKind.myTimer;
}

/** One box of the grid with what its read answers for the person who looks at it, and in *Change* its menu. */
export function GridBox({ dashboard, box, at, changing, grid, onChangeBox }: GridBoxProps) {
  const read = useBoxAnswer(dashboard.id, box);
  // A box grows with what it holds: the page shows the boxes once their first reads are in, so none pushes another.
  useHoldWhileReading(read.isLoading);
  // A box whose content is loaded when first shown is held only once that content stands (what it shows now, `shownBy`).
  const shows = shownBy(box);
  const [shownFor, setShownFor] = useState("");
  const lazy = box.kind === boxKind.smallTimeline || box.kind === boxKind.recentChanges;
  return (
    <BoxFrame
      box={box}
      placing={{
        drag: grid.draggable
          ? {
              move: grid.handlers(at, dragKinds.dashboardBox.kind),
              resize: grid.handlers(at, dragKinds.dashboardCorner.kind),
            }
          : undefined,
        dragging: grid.dragged === at,
        keys: grid.keyed === at,
        onKeyDown: grid.onKeyDown,
        onBlur: grid.onBlur,
        onPress: () => {
          grid.onPressHandle(at);
        },
      }}
      // The answer of what the box was before it was changed does not count: it is held from its own first read.
      ready={
        isHeld(box) &&
        read.data !== undefined &&
        !read.isPlaceholderData &&
        (!lazy || shownFor === shows)
      }
      menu={
        changing ? (
          <BoxMenu title={box.title} actions={grid.actionsOf(box, at, onChangeBox)} />
        ) : null
      }
    >
      <BoxContent
        box={box}
        read={read}
        onShown={() => {
          setShownFor(shows);
        }}
      />
    </BoxFrame>
  );
}
