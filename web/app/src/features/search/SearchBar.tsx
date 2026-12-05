import {
  Alert,
  alertTone,
  DelayedSkeleton,
  useHoldWhileReading,
  useLayout,
  part,
  partOf,
} from "@bugaboo/ui";
import { useEffect, useState, type ReactNode } from "react";

import { messageOf } from "../../shared/errors.ts";

import { useSearchFields, type SearchFieldsAnswer } from "./search-fields.ts";
import { useSearchLanguageRead } from "./search-language.ts";
import { PhoneFilters, type PhoneFiltersProps } from "./PhoneFilters.tsx";
import { SearchBarBody } from "./SearchBarBody.tsx";
import { useSearchKey } from "./use-search-key.ts";
import { useSearchBar, type SearchBarInput } from "./use-search-bar.ts";
import { WaitingWordsBox, WordsBox } from "./WordsBox.tsx";

export interface SearchBarProps {
  /** The canonical text the address holds. */
  readonly text: string;
  /** Writes the canonical text of the search into the address. */
  readonly onText: SearchBarInput["onText"];
  /** The ID of the project the search looks in; none looks in every project the person sees. */
  readonly within?: string;
  /** Called when the text in the box has a mistake (`true`) or has none (`false`). */
  readonly onStale?: (stale: boolean) => void;
  /** Buttons for what is done with the search (*Save search*, *Share*, *Help*), at the end. */
  readonly actions?: ReactNode;
  /** How the results are shown: on a phone *Group by* is in the sheet of the filters (D2). */
  readonly listView?: NonNullable<PhoneFiltersProps["listView"]>;
  /** What a phone shows in the row of its one button, before it: *New issue* and *Legend* of a list. */
  readonly phoneStart?: ReactNode;
  /** What the bar searches is still read (the text of a project's own list): it waits, as for its language. */
  readonly waiting?: boolean;
}

/** What stands where the bar will be while it is read; on a phone the words box comes above the row of *Filters*, so its place is kept. */
function WaitingBar({ phone }: { readonly phone: boolean }) {
  return (
    <>
      {phone ? <WaitingWordsBox /> : null}
      <DelayedSkeleton lines={1} />
    </>
  );
}

/**
 * The search bar above every list (QRY-01 to QRY-03, UX design section 4.3): Simple search with
 * filter buttons, or Advanced search as text. Both edit the same tree, so switching never loses
 * anything. On a phone it is one button, *Filters (n)*, that opens the same in a sheet.
 */
export function SearchBar({
  text,
  onText,
  within,
  onStale,
  actions,
  listView,
  phoneStart,
  waiting = false,
}: SearchBarProps) {
  const languageRead = useSearchLanguageRead();
  const language = languageRead.data;
  const fields = useSearchFields(within);
  // Inside a hold the bar waits for its first reads with the rest (UX §6.4); a read that failed ends the wait.
  useHoldWhileReading(waiting || languageRead.isLoading || fields.isLoading);
  const phone = useLayout() === "phone";
  const failed = fields.isError ? (
    <Alert tone={alertTone.danger}>{messageOf(fields.error)}</Alert>
  ) : null;
  const bar = fields.isError ? null : waiting ||
    language === undefined ||
    fields.data === undefined ? (
    <WaitingBar phone={phone} />
  ) : (
    <LoadedBar
      language={language}
      answer={fields.data}
      text={text}
      onText={onText}
      onStale={onStale}
      actions={actions}
      listView={listView}
    />
  );
  // On a phone the row of its buttons stands from the start, and what comes before *Filters* (*New
  // issue*) stays the same element while the bar loads, and when it could not (UX §6.4: the focus can
  // come back to it).
  return phone ? (
    <div {...partOf(part.searchBar)}>
      <div {...partOf(part.searchBarHead)}>
        {phoneStart}
        {bar}
      </div>
      {failed}
    </div>
  ) : (
    (failed ?? bar)
  );
}

type LoadedProps = Omit<SearchBarProps, "within" | "onStale" | "listView" | "phoneStart"> & {
  readonly onStale: ((stale: boolean) => void) | undefined;
  readonly listView: PhoneFiltersProps["listView"];
  /** The fields the person may read, their names and the ones a timeline groups by. */
  readonly answer: SearchFieldsAnswer;
} & Required<Pick<Parameters<typeof useSearchBar>[0], "language">>;

function LoadedBar(props: LoadedProps) {
  const { language, answer, text, onText, onStale, actions, listView } = props;
  const { fields, names, timelineGroups } = answer;
  const bar = useSearchBar({ language, fields, text, onText });
  const stale = bar.answer.mistakes.length > 0;
  useEffect(() => {
    onStale?.(stale);
  }, [onStale, stale]);
  const [open, setOpen] = useState(false);
  const container = useSearchKey(() => {
    setOpen(true);
  });
  const phone = useLayout() === "phone";
  const words = <WordsBox bar={bar} />;
  // On a phone what is done with the search stands in the foot of the sheet, next to *Done*, and the
  // words box above the row of *Filters*, out of the sheet (UX §4.3).
  const body = (
    <SearchBarBody
      language={language}
      fields={fields}
      names={names}
      bar={bar}
      words={phone ? undefined : words}
      actions={phone ? undefined : actions}
    />
  );
  if (!phone) {
    return (
      <div {...partOf(part.searchBar, { variants: ["box"] })} ref={container}>
        {body}
      </div>
    );
  }
  return (
    <>
      {words}
      <PhoneFilters
        search={bar.search}
        mistakes={bar.answer.mistakes.length}
        open={open}
        onOpenChange={setOpen}
        fields={{ names, timelineGroups }}
        listView={listView}
        footer={actions}
      >
        {body}
      </PhoneFilters>
    </>
  );
}
