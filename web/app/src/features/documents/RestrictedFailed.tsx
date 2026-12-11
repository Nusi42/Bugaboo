import { t } from "@bugaboo/messages";
import { Alert, alertTone, Button, buttonLook, Window } from "@bugaboo/ui";

import { messageOf } from "../../shared/errors.ts";
import { useWindowProps } from "../../shared/use-window-props.ts";
import { windowForms } from "../../shared/window-forms.ts";

/** The window when the folder or document could not be read: it says why, in the server's words, and closes. */
export function RestrictedFailed({
  error,
  onClose,
}: {
  readonly error: unknown;
  readonly onClose: () => void;
}) {
  return (
    <Window
      {...useWindowProps(windowForms.restricted)}
      title={t("documents.restricted.title-failed")}
      isOpen
      onOpenChange={(isOpen) => {
        if (!isOpen) {
          onClose();
        }
      }}
      footer={
        <Button look={buttonLook.quiet} onPress={onClose}>
          {t("common.close")}
        </Button>
      }
    >
      <Alert tone={alertTone.danger}>{messageOf(error)}</Alert>
    </Window>
  );
}
