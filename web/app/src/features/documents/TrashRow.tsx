import { t } from "@bugaboo/messages";
import {
  Alert,
  alertTone,
  Button,
  buttonLook,
  DataCell,
  DataRow,
  DataRowHead,
  dataCellVariant,
  Icon,
  iconSize,
  partOf,
  part,
} from "@bugaboo/ui";

import { messageOf } from "../../shared/errors.ts";
import { formatDateTime } from "../../shared/format.ts";
import { personNameInside } from "../../shared/person.ts";
import { entryIcon } from "./documents.ts";
import { useRestoreFromTrash, type ShownTrashed } from "./trash.ts";

/** Where it was: the folders it sat in, the top first, or the top itself. */
function fromText(item: ShownTrashed): string {
  const steps = item.from ?? [];
  const [first, ...rest] = steps;
  if (first === undefined) {
    return t("documents.trash.from-top");
  }
  return rest.reduce(
    (before, step) => t("documents.trash.path-step", { path: before, name: step.name }),
    first.name,
  );
}

/** What went in with a folder, as far as the reader sees it: a kind with none is left out, and so is the line when both are none. */
function insideWords(pages: number, files: number): string | null {
  if (pages === 0 && files === 0) {
    return null;
  }
  if (files === 0) {
    return t("documents.trash.inside-pages", { pages });
  }
  return pages === 0
    ? t("documents.trash.inside-files", { files })
    : t("documents.trash.inside", { pages, files });
}

/** For a folder, how many pages and files went in with it, as far as the reader sees them. */
function insideText(item: ShownTrashed) {
  const { pages_inside: pages, files_inside: files } = item;
  const words =
    pages === undefined || pages === null || files === undefined || files === null
      ? null
      : insideWords(pages, files);
  return words === null ? null : <span {...partOf(part.muted)}>{words}</span>;
}

/** One folder or document in the trash: its name, where it was, who deleted it and when, and *Restore* where the reader may. */
export function TrashRow({
  project,
  item,
  mayRestore,
}: {
  readonly project: string;
  readonly item: ShownTrashed;
  readonly mayRestore: boolean;
}) {
  const restore = useRestoreFromTrash();
  const who =
    item.deleted_by === undefined || item.deleted_by === null
      ? t("person.someone-inside")
      : personNameInside(item.deleted_by);
  return (
    <DataRow>
      <DataRowHead>
        <span {...partOf(part.documentTrashName)}>
          {item.kind === undefined || item.kind === null ? null : (
            <Icon name={entryIcon[item.kind]} size={iconSize.small} />
          )}
          <span {...partOf(part.wrap)}>{item.name}</span>
          {insideText(item)}
        </span>
      </DataRowHead>
      <DataCell label={t("documents.trash.column-from")}>{fromText(item)}</DataCell>
      <DataCell label={t("documents.trash.column-by")}>
        {item.deleted_at === undefined || item.deleted_at === null
          ? t("documents.trash.deleted-by-no-time", { who })
          : t("documents.trash.deleted-by", { who, when: formatDateTime(item.deleted_at) })}
      </DataCell>
      <DataCell variant={dataCellVariant.action}>
        {restore.isError ? <Alert tone={alertTone.danger}>{messageOf(restore.error)}</Alert> : null}
        {mayRestore ? (
          <Button
            look={buttonLook.quiet}
            isPending={restore.isPending}
            aria-label={t("documents.trash.restore-named", { name: item.name })}
            onPress={() => {
              restore.mutate({ params: { path: { project, document: item.id } } });
            }}
          >
            {t("documents.trash.restore")}
          </Button>
        ) : null}
      </DataCell>
    </DataRow>
  );
}
