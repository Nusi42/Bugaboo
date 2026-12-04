import { createRoute, lazyRouteComponent } from "@tanstack/react-router";

import { paths } from "../shared/paths.ts";
import { mySettingsRoute } from "./layouts.tsx";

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
