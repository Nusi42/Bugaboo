import { createRoute, lazyRouteComponent } from "@tanstack/react-router";

import { paths } from "../shared/paths.ts";
import { mySettingsRoute, organizationSettingsRoute } from "./layouts.tsx";
import { OnlyWith } from "./OnlyWith.tsx";
import { loadsScreen } from "./preload.ts";

const BackupsScreen = lazyRouteComponent(() => import("../features/admin/index.ts"), "BackupsPage");
const VirusCheckScreen = lazyRouteComponent(
  () => import("../features/admin/index.ts"),
  "VirusCheckPage",
);
const FileStorageScreen = lazyRouteComponent(
  () => import("../features/admin/index.ts"),
  "FileStoragePage",
);
const AboutScreen = lazyRouteComponent(() => import("../features/about/index.ts"), "AboutPage");

export const backupsRoute = createRoute({
  getParentRoute: () => organizationSettingsRoute,
  path: paths.backups,
  loader: loadsScreen(BackupsScreen),
  component: function Backups() {
    return (
      <OnlyWith path={paths.backups}>
        <BackupsScreen />
      </OnlyWith>
    );
  },
});

/** *Virus check* (ATT-05): the address of the scanner and the files that wait for it. */
export const virusCheckRoute = createRoute({
  getParentRoute: () => organizationSettingsRoute,
  path: paths.virusCheck,
  loader: loadsScreen(VirusCheckScreen),
  component: function VirusCheck() {
    return (
      <OnlyWith path={paths.virusCheck}>
        <VirusCheckScreen />
      </OnlyWith>
    );
  },
});

/** *File storage* (ATT-06): which store holds the files, and *Check now*. */
export const fileStorageRoute = createRoute({
  getParentRoute: () => organizationSettingsRoute,
  path: paths.fileStorage,
  loader: loadsScreen(FileStorageScreen),
  component: function FileStorage() {
    return (
      <OnlyWith path={paths.fileStorage}>
        <FileStorageScreen />
      </OnlyWith>
    );
  },
});

/** *About*: every signed-in person may open it, so it asks for no permission. */
export const aboutRoute = createRoute({
  getParentRoute: () => mySettingsRoute,
  path: paths.about,
  loader: loadsScreen(AboutScreen),
  component: AboutScreen,
});
