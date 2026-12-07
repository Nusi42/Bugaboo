import { createRoute, lazyRouteComponent } from "@tanstack/react-router";

import { paths, routeParam } from "../shared/paths.ts";
import { useAddressPart } from "./address-part.ts";
import { organizationSettingsRoute } from "./layouts.tsx";
import { OnlyWith } from "./OnlyWith.tsx";
import { loadsScreen } from "./preload.ts";

// *Ready-made pages* (DOC-06): loaded when first opened, like the other settings.
const ReadyMadePagesScreen = lazyRouteComponent(
  () => import("../features/settings/index.ts"),
  "ReadyMadePagesPage",
);
const ReadyMadePageScreen = lazyRouteComponent(
  () => import("../features/settings/index.ts"),
  "ReadyMadePageScreen",
);

/** *Organization settings › Work › Ready-made pages*: the list. */
export const readyMadePagesRoute = createRoute({
  getParentRoute: () => organizationSettingsRoute,
  path: paths.readyMadePages,
  loader: loadsScreen(ReadyMadePagesScreen),
  component: function ReadyMadePages() {
    return (
      <OnlyWith path={paths.readyMadePages}>
        <ReadyMadePagesScreen />
      </OnlyWith>
    );
  },
});

/** One ready-made page in its editor, `/settings/ready-made-pages/<ID>`. */
export const readyMadePageRoute = createRoute({
  getParentRoute: () => organizationSettingsRoute,
  path: paths.readyMadePage,
  loader: loadsScreen(ReadyMadePageScreen),
  component: function ReadyMadePage() {
    const page = useAddressPart(routeParam.page);
    return (
      <OnlyWith path={paths.readyMadePages}>
        {page === undefined ? null : <ReadyMadePageScreen id={page} />}
      </OnlyWith>
    );
  },
});
