import { t } from "@bugaboo/messages";
import {
  Alert,
  alertTone,
  Card,
  DataTable,
  DelayedSkeleton,
  partOf,
  part,
  ShowMoreOf,
} from "@bugaboo/ui";

import { messageOf } from "../../shared/errors.ts";
import { linesFrom } from "../../shared/paged.ts";
import { projectPages } from "../../shared/project-pages.ts";
import { ProjectGate, type OneProject } from "../projects/index.ts";
import { StaysText } from "./StaysText.tsx";
import { TrashRow } from "./TrashRow.tsx";
import { trashed, useTrash } from "./trash.ts";

/** The trash of a project once it is known. */
function Trash({ project }: { readonly project: OneProject }) {
  const { short_name: shortName, name } = project.project;
  const trash = useTrash(shortName);
  const items = linesFrom(trash.data?.pages, trashed);
  const first = trash.data?.pages[0];
  return (
    <Card heading={t("documents.trash.title", { project: name })} level={1}>
      <StaysText trashDays={first?.trash_days} keptYears={first?.kept_years} />
      {trash.isError ? <Alert tone={alertTone.danger}>{messageOf(trash.error)}</Alert> : null}
      {trash.isPending ? <DelayedSkeleton /> : null}
      {!trash.isPending && !trash.isError && items.length === 0 ? (
        <p {...partOf(part.muted)}>{t("documents.trash.none")}</p>
      ) : null}
      {items.length > 0 ? (
        <DataTable
          flush
          label={t("documents.trash.list")}
          columns={[
            t("documents.trash.column-name"),
            t("documents.trash.column-from"),
            t("documents.trash.column-by"),
            { hidden: t("documents.trash.restore") },
          ]}
        >
          {items.map((item) => (
            <TrashRow
              key={item.id}
              project={shortName}
              item={item}
              mayRestore={project.permissions.includes("delete-documents")}
            />
          ))}
        </DataTable>
      ) : null}
      <ShowMoreOf label={t("documents.trash.show-more")} list={trash} />
    </Card>
  );
}

/**
 * The trash of a project's documents (DOC-08, UX §4.8): the folders and documents deleted on their own, newest first, with
 * who deleted each and when, and *Restore* for a person with *Delete documents*. A folder comes back with what was
 * deleted with it. How long the trash lists them, and how long the project keeps them, come with the page from the server.
 */
export function TrashPage({ address }: { readonly address: string }) {
  return (
    <ProjectGate address={address} page={projectPages.documentsTrash}>
      {(project) => <Trash project={project} />}
    </ProjectGate>
  );
}
