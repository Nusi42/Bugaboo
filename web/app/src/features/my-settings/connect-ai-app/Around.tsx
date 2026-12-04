import { t } from "@bugaboo/messages";
import { Alert, alertTone, Link, partOf, part } from "@bugaboo/ui";

import { paths } from "../../../shared/paths.ts";
import { mayOpen } from "../../../shared/places.ts";
import { usePermissions } from "../../../shared/use-me.ts";
import { AI_APPS_DOCS } from "../../../shared/user-docs.ts";

/** Said when AI apps are off: an administrator gets the way to the switch, everybody else whom to ask. */
export function AppsOff() {
  const may = mayOpen(paths.aiApps, usePermissions());
  return (
    <Alert tone={alertTone.warning}>
      <span>{t(may ? "connect-ai-app.off-admin" : "connect-ai-app.off")}</span>
      {may ? <Link href={paths.aiApps}>{t("connect-ai-app.switch-on")}</Link> : null}
    </Alert>
  );
}

/** Where to go on from the page: the apps the person allowed, and the user docs on AI apps. */
export function OnwardLinks() {
  return (
    <div {...partOf(part.row)}>
      <Link href={paths.connectedApps}>{t("connect-ai-app.connected")}</Link>
      <Link href={AI_APPS_DOCS} external>
        {t("connect-ai-app.docs")}
      </Link>
    </div>
  );
}
