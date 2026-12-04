import { useQuickResults } from "../features/shell/index.ts";
import { StartScreen } from "./start-screen.ts";

/** The start page, with the pages quick search knows to choose from (UX §4.13). */
export function StartPageRoute() {
  const { groups } = useQuickResults("");
  // Only what opens a page can be a start page: an action has no address.
  // What the empty window of quick search offers (saved searches, actions) is no page to start on.
  const pages = groups
    .filter((group) => group.offeredEmpty !== true)
    .flatMap((group) =>
      group.results.flatMap((result) =>
        result.path === undefined
          ? []
          : [
              {
                path: result.path,
                title:
                  result.place === undefined ? result.title : `${result.title} (${result.place})`,
              },
            ],
      ),
    );
  return <StartScreen pages={pages} />;
}
