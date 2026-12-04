import { ApiError } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { Alert, alertTone, Link, partOf, part } from "@bugaboo/ui";

import { paths } from "../../shared/paths.ts";

/** The plain sentence for a request the server could not take: an app it does not know, or one it cannot answer. */
function refusal(error: unknown): string {
  if (error instanceof ApiError) {
    if (error.problem?.code === "ai.off") {
      return t("connect.off");
    }
    if (error.problem?.code === "request.invalid") {
      return t("connect.invalid");
    }
  }
  return t("connect.unknown");
}

/**
 * Why the request of an app cannot be answered, and the way to *Connect an AI app*: the page is opened by an app, so a
 * person who opened it by hand learns there how to connect one (AI-22).
 */
export function Refused({ error }: { readonly error: unknown }) {
  return (
    <>
      <Alert tone={alertTone.danger}>{refusal(error)}</Alert>
      <p {...partOf(part.text)}>{t("connect.how-to")}</p>
      <Link href={paths.connectAiApp}>{t("nav.connect-ai-app")}</Link>
    </>
  );
}
