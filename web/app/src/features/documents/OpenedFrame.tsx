import { t } from "@bugaboo/messages";
import { Button, buttonLook, iconName, partOf, part, useLayout } from "@bugaboo/ui";
import { useState, type ReactNode } from "react";

import { DocumentAround } from "./DocumentAround.tsx";
import { DocumentMain } from "./DocumentMain.tsx";
import type { DocumentShown } from "./documents.ts";
import { useActionsOf } from "./open-hooks.ts";
import type { BarButton } from "./PhoneDocumentBar.tsx";
import { useDocumentFollow, type DocumentFollow } from "./side/follow.ts";
import { FollowTop } from "./side/FollowTop.tsx";

export interface OpenedFrameProps {
  readonly item: DocumentShown;
  /** What stands beside the name: *Edit*, *Save*, where the save stands. */
  readonly actions?: ReactNode;
  /** What stands in place of the body of its kind: the page that is read and edited. */
  readonly body?: ReactNode;
  /** The buttons of the bar of a phone before *Info*: *Edit*. */
  readonly bar?: readonly BarButton[];
  /** A page is being edited: the bar of a phone has `barEnd` in the place of *Follow* then. */
  readonly editing?: boolean;
  /** What stands in the place of *Follow* while a page is edited: *Cancel*. */
  readonly barEnd?: readonly BarButton[];
}

/** No button of a phone bar before *Info*. */
const noBar: readonly BarButton[] = [];

/** *Follow* in the bar of a phone, for a page or a file; nothing for a folder. */
function followButton(follow: DocumentFollow): readonly BarButton[] {
  return follow.following === undefined
    ? []
    : [{ id: "follow", label: follow.barLabel, icon: iconName.bell, onPress: follow.turn }];
}

/** An open document in the middle with what stands around it: the side, *Info* on a tablet, the bar of a phone. */
export function OpenedFrame({
  item,
  actions,
  body,
  bar = noBar,
  editing = false,
  barEnd = noBar,
}: OpenedFrameProps) {
  const tablet = useLayout() === "tablet";
  const menu = useActionsOf(item);
  const follow = useDocumentFollow(item);
  const [info, setInfo] = useState(false);
  const showInfo = () => {
    setInfo(true);
  };
  return (
    <>
      <div {...partOf(part.documentsMain)}>
        <DocumentMain
          item={item}
          actions={
            <>
              {actions}
              {tablet ? (
                <Button look={buttonLook.quiet} onPress={showInfo}>
                  {t("documents.info")}
                </Button>
              ) : null}
            </>
          }
          body={body}
        />
      </div>
      <DocumentAround
        item={item}
        actions={menu}
        info={info}
        onInfo={setInfo}
        top={<FollowTop follow={follow} />}
        bar={[
          ...bar,
          { id: "info", label: t("documents.info"), icon: iconName.info, onPress: showInfo },
          // While a page is edited, *Save* and *Cancel* take the places of *Edit* and *Follow*: no place of the bar moves.
          ...(editing ? barEnd : followButton(follow)),
        ]}
      />
    </>
  );
}
