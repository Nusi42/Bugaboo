import { t } from "@bugaboo/messages";
import {
  Alert,
  alertTone,
  Icon,
  iconName,
  iconSize,
  Link,
  partOf,
  part,
  ShowMoreOf,
  type IconName,
} from "@bugaboo/ui";

import { documentAddress } from "../../../shared/document-address.ts";
import { messageOf } from "../../../shared/errors.ts";
import { FoundText } from "../../../shared/FoundText.tsx";
import { entryKind } from "../documents.ts";
import { useDocumentSearch, type Hit } from "./use-document-search.ts";

/** The icon of a hit: a folder, a page or a file. */
function iconOf(hit: Hit): IconName {
  if (hit.kind === entryKind.folder) {
    return iconName.folder;
  }
  return hit.kind === entryKind.file ? iconName.file : iconName.page;
}

/** Where the words were found, in words. */
function foundIn(hit: Hit): string {
  if (hit.found_in === "page") {
    return t("documents.found-in-page");
  }
  return hit.found_in === "file" ? t("documents.found-in-file") : t("documents.found-in-name");
}

/** What names a hit among the others: two projects may have the same address. */
function keyOf(hit: Hit): string {
  return [hit.project?.short_name ?? "", hit.id ?? ""].join("/");
}

/** One hit: its name as a link, the folders it is in as far as the reader sees them, where the words were found. */
function HitRow({ hit, words }: { readonly hit: Hit; readonly words: string }) {
  const { id, name } = hit;
  const short = hit.project?.short_name;
  if (typeof id !== "string" || typeof name !== "string" || typeof short !== "string") {
    return null;
  }
  const folders = (hit.path ?? []).map((step) => step.name);
  return (
    <li {...partOf(part.documentHit)}>
      <span {...partOf(part.documentHitName)}>
        <Icon name={iconOf(hit)} size={iconSize.small} />
        <Link href={documentAddress(short, id, name)}>
          <FoundText text={name} query={words} />
        </Link>
      </span>
      <span {...partOf(part.muted)}>{[short, ...folders].join(" / ")}</span>
      <span {...partOf(part.muted)}>{foundIn(hit)}</span>
      {typeof hit.piece === "string" && hit.piece !== "" && hit.found_in !== "name" ? (
        <span {...partOf(part.documentHitPiece)}>
          <FoundText text={hit.piece} query={words} />
        </span>
      ) : null}
    </li>
  );
}

/**
 * The hits of a search of documents, a page at a time with *Show more* and no total (ADR-0051, decision 7). Nothing is
 * shown before words are typed; a search without a hit says so.
 */
export function SearchHits({
  words,
  project,
}: {
  readonly words: string;
  readonly project: string | null;
}) {
  const { list, hits, settled, waiting } = useDocumentSearch(words, project);
  if (settled === "") {
    return null;
  }
  if (list.isError) {
    return <Alert tone={alertTone.danger}>{messageOf(list.error)}</Alert>;
  }
  if (hits.length === 0 && list.isSuccess) {
    return <p {...partOf(part.muted)}>{t("documents.search-nothing")}</p>;
  }
  return (
    <div {...partOf(part.stack)} aria-busy={waiting}>
      <ul {...partOf(part.list)}>
        {hits.map((hit) => (
          <HitRow key={keyOf(hit)} hit={hit} words={words} />
        ))}
      </ul>
      <ShowMoreOf label={t("documents.search-more")} list={list} />
    </div>
  );
}
