import type { Schema } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { Alert, alertTone } from "@bugaboo/ui";

/**
 * Why a file cannot be downloaded: it waits for its virus check, or the check held it back (ATT-05). The one note of
 * an attachment and of a file of the documents.
 */
export function CheckNote({ check }: { readonly check: Schema<"FileCheck"> }) {
  if (check === "waiting") {
    return <Alert tone={alertTone.info}>{t("files.waiting-for-check")}</Alert>;
  }
  if (check === "held-back") {
    return <Alert tone={alertTone.danger}>{t("files.held-back")}</Alert>;
  }
  return null;
}
