import { t } from "@bugaboo/messages";
import { Alert, alertTone, Card, partOf, part, ShowMoreOf, Skeleton } from "@bugaboo/ui";
import { useQuery } from "@tanstack/react-query";

import { messageOf } from "../../shared/errors.ts";
import { itemsOf } from "../../shared/paged.ts";
import { projectPages } from "../../shared/project-pages.ts";
import { ProjectGate, type OneProject } from "../projects/index.ts";
import { keepRulesOptions, periodText } from "../settings/index.ts";
import { TrashRow } from "./TrashRow.tsx";
import { trashed, useTrash } from "./trash.ts";

/** What was deleted from the trash's rules: how long it stays, in words. */
function StaysText() {
  const rules = useQuery(keepRulesOptions());
  const rule = rules.data?.rules.find((each) => each.kind === "document-trash");
  return rule === undefined ? null : (
    <p {...partOf(part.muted)}>{t("documents.trash.stays", { period: periodText(rule.period) })}</p>
  );
}

/** The trash of a project once it is known. */
function Trash({ project }: { readonly project: OneProject }) {
  const { short_name: shortName, name } = project.project;
  const trash = useTrash(shortName);
  const items = itemsOf(trash.data?.pages);
  return (
    <Card heading={t("documents.trash.title", { project: name })} level={1}>
      <StaysText />
      {trash.isError ? <Alert tone={alertTone.danger}>{messageOf(trash.error)}</Alert> : null}
      {trash.isPending ? <Skeleton lines={3} /> : null}
      {!trash.isPending && items.length === 0 ? (
        <p {...partOf(part.muted)}>{t("documents.trash.none")}</p>
      ) : (
        <ul {...partOf(part.list)} aria-label={t("documents.trash.list")}>
          {items.map((entry) => {
            const item = trashed(entry);
            return item === undefined ? null : (
              <TrashRow
                key={item.id}
                project={shortName}
                item={item}
                mayRestore={project.permissions.includes("delete-documents")}
              />
            );
          })}
        </ul>
      )}
      <ShowMoreOf label={t("documents.trash.show-more")} list={trash} />
    </Card>
  );
}

/**
 * The trash of a project's documents (DOC-08, UX §4.8): the folders and documents deleted on their own, newest first, with
 * who deleted each and when, and *Restore* for a person with *Delete documents*. A folder comes back with what was
 * deleted with it. How long they stay is the keep rule's, read from the server.
 */
export function TrashPage({ address }: { readonly address: string }) {
  return (
    <ProjectGate address={address} page={projectPages.documentsTrash}>
      {(project) => <Trash project={project} />}
    </ProjectGate>
  );
}
