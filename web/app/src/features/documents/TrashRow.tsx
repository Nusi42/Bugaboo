import { t } from "@bugaboo/messages";
import { Alert, alertTone, Button, buttonLook, partOf, part } from "@bugaboo/ui";

import { messageOf } from "../../shared/errors.ts";
import { formatDateTime } from "../../shared/format.ts";
import { personNameInside } from "../../shared/person.ts";
import { useRestoreFromTrash, type ShownTrashed } from "./trash.ts";

/** Where it was: the folders it sat in, the top first, or the top itself. */
function fromText(item: ShownTrashed): string {
  const steps = item.from ?? [];
  const [first, ...rest] = steps;
  if (first === undefined) {
    return t("documents.trash.from-top");
  }
  const path = rest.reduce(
    (before, step) => t("documents.trash.path-step", { path: before, name: step.name }),
    first.name,
  );
  return t("documents.trash.from", { path });
}

/** One folder or document in the trash: what it is, who deleted it and when, and *Restore* where the reader may. */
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
  return (
    <li {...partOf(part.documentsVersion)}>
      <div {...partOf(part.filesInfo)}>
        <span {...partOf(part.strong)}>{item.name}</span>
        <span {...partOf(part.filesMeta)}>
          {t("documents.trash.deleted-by", {
            who:
              item.deleted_by === undefined || item.deleted_by === null
                ? t("person.someone-inside")
                : personNameInside(item.deleted_by),
            when:
              item.deleted_at === undefined || item.deleted_at === null
                ? ""
                : formatDateTime(item.deleted_at),
          })}
        </span>
        <span {...partOf(part.filesMeta)}>{fromText(item)}</span>
        {restore.isError ? <Alert tone={alertTone.danger}>{messageOf(restore.error)}</Alert> : null}
      </div>
      {mayRestore ? (
        <div {...partOf(part.filesActions)}>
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
        </div>
      ) : null}
    </li>
  );
}
