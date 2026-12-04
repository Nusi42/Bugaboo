import { t } from "@bugaboo/messages";
import { Announce, Icon, IssueId, iconSize, partOf, part, rowStates, useLayout } from "@bugaboo/ui";
import { Header, ListBox, ListBoxItem, ListBoxSection } from "react-aria-components";

import { FoundText } from "../../shared/FoundText.tsx";
import { keyNames } from "./key-words.ts";
import { Keys } from "./Keys.tsx";
import { announcement, noteOf } from "./quick-search-announce.ts";
import { busyKeys, countOf, resultKey } from "./quick-search-collect.ts";
import type { QuickResult } from "./quick-search-sources.ts";
import type { QuickFound } from "./use-quick-results.ts";

/** The way a list that appears gives its first result the virtual focus. */
const focusFirst = "first";

export interface QuickResultsProps {
  readonly found: QuickFound;
  /** What was typed: the letters of a result that match it are marked. */
  readonly query: string;
  /** Changes when the list is to be made new, so that its first result gets the focus. */
  readonly listKey: number;
  /** Opens a result by its name. */
  readonly onOpen: (key: string | number) => void;
}

interface QuickItemProps {
  /** The name of the result among all of them. */
  readonly id: string;
  readonly result: QuickResult;
  readonly query: string;
}

/** What stands before the name of a result: the marks of an issue, its ID, or the icon of what it is. */
function Lead({ result }: { readonly result: QuickResult }) {
  if (result.issue !== undefined) {
    return result.issue.lead;
  }
  if (result.issueId !== undefined) {
    return <IssueId id={result.issueId} />;
  }
  return result.icon === undefined ? null : <Icon name={result.icon} size={iconSize.small} />;
}

/**
 * One result (UX §6.2): what it is, its name with the letters that matched marked, and where it lives
 * at the end. An issue reads as in every row of issues, tinted and edged as it: its status, ID and
 * type first, then its title, then its priority (R9). The result that has the focus shows the key
 * that opens it, for the eye only: a screen reader hears the list's own words.
 */
function QuickItem({ id, result, query }: QuickItemProps) {
  const { issue } = result;
  // A phone has room for the priority as its icon only, and no key to press Enter on.
  const narrow = useLayout() === "phone";
  return (
    <ListBoxItem
      id={id}
      textValue={result.title}
      {...partOf(part.quickSearchItem, {
        states: issue === undefined ? [] : rowStates(issue),
        variants: [result.way !== undefined && "way"],
      })}
    >
      <span {...partOf(part.quickSearchTitle)}>
        <Lead result={result} />
        <span {...partOf(part.quickSearchName)}>
          <FoundText text={result.title} query={result.way === undefined ? query : ""} />
        </span>
        {result.place === undefined ? null : (
          <span {...partOf(part.quickSearchPlace)}>{result.place}</span>
        )}
        {issue === undefined ? null : (
          <span {...partOf(part.quickSearchPriority)}>{narrow ? issue.endNarrow : issue.end}</span>
        )}
        {narrow ? null : (
          <span {...partOf(part.quickSearchEnter)} aria-hidden>
            <Keys sequence={keyNames.enter} />
          </span>
        )}
      </span>
    </ListBoxItem>
  );
}

/**
 * What quick search found, grouped by where it was found, each group with its count, in a box of one
 * height that scrolls (UX §6.4), under the line that teaches.
 */
export function QuickResults({ found, query, listKey, onOpen }: QuickResultsProps) {
  const { groups, waiting } = found;
  const note = noteOf(found, query);
  return (
    <div {...partOf(part.quickSearchList)}>
      {note === undefined ? null : <p {...partOf(part.quickSearchNote)}>{note}</p>}
      <ItemList groups={groups} waiting={waiting} query={query} listKey={listKey} onOpen={onOpen} />
      {found.failed ? <p {...partOf(part.quickSearchQuiet)}>{t("search.partial")}</p> : null}
      <Announce>
        {announcement(found).map((sentence) => (
          <span key={sentence} {...partOf(part.quickSearchSaid)}>
            {sentence}
          </span>
        ))}
      </Announce>
    </div>
  );
}

interface ItemListProps extends Omit<QuickResultsProps, "found"> {
  readonly groups: QuickFound["groups"];
  readonly waiting: boolean;
}

/** The list box of the results. */
function ItemList({ groups, waiting, query, listKey, onOpen }: ItemListProps) {
  return (
    // The list is busy while the server has yet to answer for the words now typed. React Aria
    // drops `aria-busy` from the section of a group, so it is set on the element around the whole
    // list, the smallest one that renders it; the rows of busy groups are disabled besides.
    <div aria-busy={waiting}>
      <ListBox
        key={listKey}
        // oxlint-disable-next-line jsx-a11y/no-autofocus -- UX §8 (keyboard and screen reader) and the WP-09 acceptance line (the results are a list box, the arrow keys move, Enter opens): the rule guards against taking the focus of the page when it loads; this gives only the virtual focus inside the list box of a dialog that is open already, the focus of the page stays in the box, and it is the first result that Enter opens
        autoFocus={focusFirst}
        disabledKeys={busyKeys(groups)}
        aria-label={t("search.results")}
        {...partOf(part.quickSearchResults)}
        onAction={onOpen}
      >
        {groups.map((group) => {
          const count = countOf(group);
          return (
            <ListBoxSection key={group.id} {...partOf(part.column)}>
              <Header {...partOf(part.quickSearchHeading)}>
                {count === 0 ? group.heading : t("search.group", { heading: group.heading, count })}
              </Header>
              {group.results.map((result) => (
                <QuickItem
                  key={resultKey(group, result)}
                  id={resultKey(group, result)}
                  result={result}
                  query={query}
                />
              ))}
            </ListBoxSection>
          );
        })}
      </ListBox>
    </div>
  );
}
