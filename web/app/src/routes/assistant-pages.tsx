import { createRoute, lazyRouteComponent } from "@tanstack/react-router";

import { paths } from "../shared/paths.ts";
import { mySettingsRoute, organizationSettingsRoute } from "./layouts.tsx";
import { OnlyWith } from "./OnlyWith.tsx";
import { loadsScreen } from "./preload.ts";

/** *My settings › Assistant*: the look-ups the assistant may use for one of the person's questions (WP-15). */
export const assistantSettingsRoute = createRoute({
  getParentRoute: () => mySettingsRoute,
  path: paths.assistantSettings,
  component: lazyRouteComponent(() => import("../features/my-settings/index.ts"), "AssistantPage"),
});

/** *My settings › Connect an AI app*: the address of Bugaboo for AI apps and what to type in each (AI-20). */
export const connectAiAppRoute = createRoute({
  getParentRoute: () => mySettingsRoute,
  path: paths.connectAiApp,
  component: lazyRouteComponent(
    () => import("../features/my-settings/index.ts"),
    "ConnectAiAppPage",
  ),
});

const AiAppsScreen = lazyRouteComponent(
  () => import("../features/settings/index.ts"),
  "AiAppsCard",
);

/** *Organization settings › Connections › AI apps*: whether AI apps may sign in, and their web addresses (AI-22). */
export const aiAppsRoute = createRoute({
  getParentRoute: () => organizationSettingsRoute,
  path: paths.aiApps,
  loader: loadsScreen(AiAppsScreen),
  component: function AiApps() {
    return (
      <OnlyWith path={paths.aiApps}>
        <AiAppsScreen />
      </OnlyWith>
    );
  },
});
