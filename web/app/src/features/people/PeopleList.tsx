import { t } from "@bugaboo/messages";
import {
  Alert,
  alertTone,
  RowChevron,
  SearchField,
  partOf,
  part,
  ShowMoreOf,
  useHoldWhileReading,
  useLayout,
} from "@bugaboo/ui";
import { useState } from "react";
import {
  Collection,
  ListBox,
  ListBoxItem,
  ListBoxLoadMoreItem,
  ListLayout,
  Virtualizer,
} from "react-aria-components";

import { heldText } from "../../shared/access-words.ts";
import { detailsText, listText } from "../../shared/list-text.ts";
import { messageOf } from "../../shared/errors.ts";
import { personAddress } from "../../shared/paths.ts";
import { type PersonLine, linesOf, usePeople } from "./people.ts";

/** The groups of a person as a sentence, as far as the viewer sees them; nothing when the viewer sees none. */
function groupsOf(person: PersonLine): string | undefined {
  if (person.groups === null) {
    return undefined;
  }
  return person.groups.length === 0
    ? t("people.no-groups")
    : t("people.in-groups", {
        count: person.groups.length,
        groups: listText(person.groups.map((group) => group.name)),
      });
}

/** The roles of a person, as far as the viewer sees them. */
function rolesOf(person: PersonLine): string {
  return listText(person.roles.map(heldText));
}

/** The groups and roles of a person in one line, as a card on a phone or a tablet says them. */
function factsOf(person: PersonLine): string {
  const groups = groupsOf(person);
  const roles = person.roles.length > 0 ? [rolesOf(person)] : [];
  return detailsText([...(groups === undefined ? [] : [groups]), ...roles]);
}

/** What a row says: on a computer a column each for the e-mail address, the groups and the roles (a table). */
function PersonText({ person, table }: { readonly person: PersonLine; readonly table: boolean }) {
  return (
    <span {...partOf(part.peoplePersonText, { variants: [table && "table"] })}>
      <span {...partOf(part.peoplePersonName)}>{person.name}</span>
      <span {...partOf(part.peoplePersonFacts)}>{person.email}</span>
      {table ? (
        <>
          <span {...partOf(part.peoplePersonFacts)}>{groupsOf(person) ?? ""}</span>
          <span {...partOf(part.peoplePersonFacts)}>{rolesOf(person)}</span>
        </>
      ) : (
        <span {...partOf(part.peoplePersonFacts)}>{factsOf(person)}</span>
      )}
    </span>
  );
}

/** The heads of the columns of the table on a computer: for the eye, as every row says what it is. */
function TableHead() {
  return (
    <div {...partOf(part.peopleHead)} aria-hidden>
      <span>{t("people.column-name")}</span>
      <span>{t("people.column-email")}</span>
      <span>{t("people.column-groups")}</span>
      <span>{t("people.column-roles")}</span>
    </div>
  );
}

interface RowsProps {
  readonly lines: readonly PersonLine[];
  readonly onLoadMore: () => void;
  /** A computer shows the people as a table. */
  readonly table: boolean;
}

/** The rows, drawn only where they are on screen. A row opens the page of the person. */
function Rows({ lines, onLoadMore, table }: RowsProps) {
  return (
    <Virtualizer layout={ListLayout}>
      <ListBox aria-label={t("people.list")} {...partOf(part.people)}>
        <Collection items={lines}>
          {(person) => (
            <ListBoxItem
              id={person.id}
              href={personAddress(person.id)}
              textValue={person.name}
              {...partOf(part.peoplePerson)}
            >
              <PersonText person={person} table={table} />
              <RowChevron />
            </ListBoxItem>
          )}
        </Collection>
        <ListBoxLoadMoreItem onLoadMore={onLoadMore} />
      </ListBox>
    </Virtualizer>
  );
}

/**
 * The people (SEC-02): a searchable list that draws only the rows that are on screen, a page at a
 * time. Whoever sees this holds *Manage people*, so names and addresses are shown; groups and
 * roles only as far as the viewer may see them.
 */
export function PeopleList() {
  const [query, setQuery] = useState("");
  const people = usePeople(query.trim());
  const table = useLayout() === "computer";
  useHoldWhileReading(people.isLoading);
  const lines = linesOf(people.data?.pages);
  const more = (): void => {
    if (people.hasNextPage && !people.isFetchingNextPage) {
      void people.fetchNextPage();
    }
  };
  return (
    <div {...partOf(part.stack)}>
      <SearchField
        label={t("people.search")}
        clearLabel={t("search.clear")}
        value={query}
        onChange={setQuery}
      />
      {people.isError ? <Alert tone={alertTone.danger}>{messageOf(people.error)}</Alert> : null}
      {people.isSuccess && lines.length === 0 ? (
        <p {...partOf(part.muted)}>{t("people.nothing")}</p>
      ) : (
        <>
          {table ? <TableHead /> : null}
          <Rows lines={lines} onLoadMore={more} table={table} />
        </>
      )}
      <ShowMoreOf label={t("people.more")} list={people} />
    </div>
  );
}
