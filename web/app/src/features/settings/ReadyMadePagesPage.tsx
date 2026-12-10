import { t } from "@bugaboo/messages";
import {
  Alert,
  alertTone,
  Button,
  Card,
  DataCell,
  DataRow,
  DataRowHead,
  DataTable,
  Link,
  partOf,
  part,
  Skeleton,
} from "@bugaboo/ui";
import { useNavigate } from "@tanstack/react-router";
import { Suspense, useState } from "react";

import { messageOf } from "../../shared/errors.ts";
import { filled, paths, routeParam } from "../../shared/paths.ts";
import { usePageTitle } from "../../shared/use-page.ts";
import { createReadyMadePage, NameWindow, useReadyMadePages } from "../documents/index.ts";

/** What a new ready-made page is called before the person names it. */
const NO_NAME = "";

/** The address of the editor of one ready-made page. */
function editorAddress(id: string): string {
  return filled(paths.readyMadePage, routeParam.page, id);
}

/** *New ready-made page*: its name first, then its editor opens. */
function NewReadyMade() {
  const navigate = useNavigate();
  const [naming, setNaming] = useState(false);
  return (
    <div>
      <Button
        onPress={() => {
          setNaming(true);
        }}
      >
        {t("documents.ready-made.new")}
      </Button>
      {naming ? (
        <Suspense fallback={null}>
          <NameWindow
            title={t("documents.ready-made.new")}
            submit={t("documents.ready-made.create")}
            name={NO_NAME}
            onName={async (name) => {
              const id = await createReadyMadePage(name);
              await navigate({ href: editorAddress(id) });
            }}
            onClose={() => {
              setNaming(false);
            }}
          />
        </Suspense>
      ) : null}
    </div>
  );
}

/**
 * *Organization settings › Work › Ready-made pages* (DOC-06, UX §4.8, §5.1): the pages people can start a new page from,
 * in every project, each with *Edit*, and *New ready-made page*. There are no ready-made pages of one project.
 */
export function ReadyMadePagesPage() {
  usePageTitle(t("nav.ready-made-pages"));
  const pages = useReadyMadePages();
  const list = pages.data ?? [];
  return (
    <Card heading={t("nav.ready-made-pages")} level={1} intro={t("documents.ready-made.intro")}>
      {pages.isError ? <Alert tone={alertTone.danger}>{messageOf(pages.error)}</Alert> : null}
      {pages.isPending ? <Skeleton lines={3} /> : null}
      {!pages.isPending && list.length === 0 ? (
        <p {...partOf(part.muted)}>{t("documents.ready-made.none")}</p>
      ) : null}
      {list.length === 0 ? null : (
        // The API keeps no author or time of a change of a ready-made page, so the table has no column *Changed*.
        <DataTable
          label={t("nav.ready-made-pages")}
          columns={[t("documents.ready-made.page"), { hidden: t("documents.ready-made.edit") }]}
        >
          {list.map((page) => (
            <DataRow key={page.id}>
              <DataRowHead>{page.name}</DataRowHead>
              <DataCell>
                <Link
                  href={editorAddress(page.id)}
                  label={t("documents.ready-made.edit-named", { name: page.name })}
                >
                  {t("documents.ready-made.edit")}
                </Link>
              </DataCell>
            </DataRow>
          ))}
        </DataTable>
      )}
      <NewReadyMade />
    </Card>
  );
}
