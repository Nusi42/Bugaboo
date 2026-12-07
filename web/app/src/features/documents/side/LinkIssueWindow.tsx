import { t } from "@bugaboo/messages";
import { Alert, alertTone, Button, buttonLook, Window } from "@bugaboo/ui";
import { useState } from "react";

import { messageOf } from "../../../shared/errors.ts";
import { useWindowProps } from "../../../shared/use-window-props.ts";
import { windowForms } from "../../../shared/window-forms.ts";
import { IssuePicker } from "../../search/index.ts";
import { linkIssue, type DocumentShown } from "../documents.ts";

export interface LinkIssueWindowProps {
  readonly item: DocumentShown;
  readonly onClose: () => void;
}

/**
 * *Link an issue* (DOC-04, UX §4.8): finds an issue by its ID or words of its title, among those the reader may see,
 * and links the page or file to it by hand. The server asks for the right to change the document or the issue.
 */
export function LinkIssueWindow({ item, onClose }: LinkIssueWindowProps) {
  const [problem, setProblem] = useState<string | undefined>();
  return (
    <Window
      {...useWindowProps(windowForms.linkIssue)}
      title={t("documents.link-issue")}
      isOpen
      onOpenChange={(isOpen) => {
        if (!isOpen) {
          onClose();
        }
      }}
      footer={
        <Button look={buttonLook.quiet} onPress={onClose}>
          {t("common.cancel")}
        </Button>
      }
    >
      <IssuePicker
        onPick={(issue) => {
          linkIssue(item, issue).then(onClose, (error: unknown) => {
            setProblem(messageOf(error));
          });
        }}
      />
      {problem === undefined ? null : <Alert tone={alertTone.danger}>{problem}</Alert>}
    </Window>
  );
}
