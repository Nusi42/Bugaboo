import { t } from "@bugaboo/messages";
import { Button, buttonLook, iconName, partOf, part, useLayout } from "@bugaboo/ui";
import { useState, type ReactNode } from "react";

import { DocumentAround } from "./DocumentAround.tsx";
import { DocumentMain } from "./DocumentMain.tsx";
import type { DocumentShown } from "./documents.ts";
import { useActionsOf } from "./open-hooks.ts";
import type { BarButton } from "./PhoneDocumentBar.tsx";
import { useDocumentFollow } from "./side/follow.ts";
import { FollowTop } from "./side/FollowTop.tsx";

export interface OpenedFrameProps {
  readonly item: DocumentShown;
  /** What stands beside the name: *Edit*, *Save*, where the save stands. */
  readonly actions?: ReactNode;
  /** What stands in place of the body of its kind: the page that is read and edited. */
  readonly body?: ReactNode;
  /** The buttons of the bar of a phone before *Info*: *Edit*. */
  readonly bar?: readonly BarButton[];
}

/** No button of a phone bar before *Info*. */
const noBar: readonly BarButton[] = [];

/** An open document in the middle with what stands around it: the side, *Info* on a tablet, the bar of a phone. */
export function OpenedFrame({ item, actions, body, bar = noBar }: OpenedFrameProps) {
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
          ...(follow.following === undefined
            ? []
            : [
                { id: "follow", label: follow.barLabel, icon: iconName.bell, onPress: follow.turn },
              ]),
        ]}
      />
    </>
  );
}
