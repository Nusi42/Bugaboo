import { t } from "@bugaboo/messages";
import { Card, Link, partOf, part } from "@bugaboo/ui";

import { aiAppsEnabledKey } from "../../shared/ai-kinds.ts";
import type { Setting } from "../../shared/my-settings.ts";
import { paths } from "../../shared/paths.ts";
import { usePageTitle } from "../../shared/use-page.ts";
import { useOrganizationSettings } from "./organization.ts";
import { AiAppAddresses } from "./AiAppAddresses.tsx";
import { OrganizationTopic } from "./OrganizationTopic.tsx";

/** The settings of the apps that may sign in, which the one settings form draws. */
const APP_TOPICS = "ai-apps.";

/** The explanation of *Let AI apps sign in*: one sentence, for the state the switch is in. */
const APP_HELPS = {
  [aiAppsEnabledKey]: (setting: Setting): string =>
    setting.value === true
      ? t("setting.ai-apps.enabled.help-on")
      : t("setting.ai-apps.enabled.help-off"),
};

/**
 * *Organization settings › Connections › AI apps*, its one card. *Apps that may sign in* (AI-22, M7-Q4, M7-F42): whether AI apps can sign in at all, which the one
 * settings form draws like any other setting, and the web addresses an administrator allows.
 */
export function AiAppsCard() {
  usePageTitle(t("nav.ai-apps"));
  // The same read as the switch draws, so the offer follows the switch at once.
  const { settings } = useOrganizationSettings(APP_TOPICS);
  const on = settings?.settings.some(
    (each) => each.key === aiAppsEnabledKey && each.value === true,
  );
  return (
    // The one card is the topic: its heading is the heading of the page.
    <Card heading={t("ai-setup.apps")} level={1} intro={t("ai-setup.apps-intro")}>
      <OrganizationTopic topics={APP_TOPICS} searchable={false} helps={APP_HELPS} />
      {on === true ? (
        <div {...partOf(part.row)}>
          <Link href={paths.connectAiApp}>{t("ai-setup.connect-now")}</Link>
        </div>
      ) : null}
      <AiAppAddresses />
    </Card>
  );
}
