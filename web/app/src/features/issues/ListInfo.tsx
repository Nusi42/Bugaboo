import { t } from "@bugaboo/messages";
import {
  Alert,
  alertTone,
  Announce,
  Button,
  buttonLook,
  part,
  partOf,
  useHoldWhileReading,
} from "@bugaboo/ui";

import { useAdvancedTyping } from "../../shared/search-bar-state.ts";
import { showSearchSheet } from "../../shared/search-sheet.ts";
import { countLine } from "./count-line.ts";
import { useFoundCount } from "./found-issues.ts";
import { useListContext } from "./list-context.ts";
import { ProjectTime } from "./ProjectTime.tsx";

export interface ListInfoProps {
  /** The name of the project, for the count line; none for every project. */
  readonly scopeName: string | undefined;
  /** The issues the list draws now. */
  readonly shown: readonly string[];
  /** The text of the search has a mistake: the list below is the last one without. */
  readonly stale: boolean;
  /** Customize is open, so the line about hidden columns does not send the person there. */
  readonly customizing: boolean;
}

/**
 * The count line above the list, *302 in Website · 13 shown* (UX §4.2), and the line that says how
 * many chosen columns gave way for lack of room (a phone draws its own few and says nothing).
 */
export function ListInfo({ scopeName, shown, stale, customizing }: ListInfoProps) {
  const { search, failure, phone, hidden } = useListContext();
  const count = useFoundCount(search);
  // The count line stands above the rows: the list is held until it is read, so it does not push them (UX §6.4).
  useHoldWhileReading(count.isLoading);
  // With no earlier list (the address itself has the mistake) the error says it all. While the person
  // is still in the box the note waits, so the list does not move under the typing (UX §4.3, §6.4).
  const typing = useAdvancedTyping();
  const note = stale && failure === null && !typing;
  if (count.data === undefined) {
    return null;
  }
  const scope = scopeName ?? t("issues.everywhere");
  const hiddenLine = customizing
    ? t("issues.columns-hidden-customizing", { count: hidden })
    : t("issues.columns-hidden", { count: hidden });
  return (
    <>
      {note ? (
        <Alert tone={alertTone.info}>
          {t("search.found-stale")}
          {phone ? (
            <div>
              <Button look={buttonLook.quiet} onPress={showSearchSheet}>
                {t("search.show-mistake")}
              </Button>
            </div>
          ) : null}
        </Alert>
      ) : null}
      <div {...partOf(part.listInfo)}>
        <p {...partOf(part.muted)}>{countLine(count.data, scope, shown.length)}</p>
        {search.within === undefined ? null : <ProjectTime project={search.within} />}
      </div>
      {hidden > 0 ? <p {...partOf(part.muted)}>{hiddenLine}</p> : null}
      <Announce>
        {t("issues.count", { count: count.data })}
        {hidden > 0 ? ` ${hiddenLine}` : null}
      </Announce>
    </>
  );
}
