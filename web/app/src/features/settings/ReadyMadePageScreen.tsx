import { t } from "@bugaboo/messages";
import { Card } from "@bugaboo/ui";
import { useNavigate } from "@tanstack/react-router";
import { Suspense } from "react";

import { messageOf } from "../../shared/errors.ts";
import { undoStore } from "../../shared/optimistic-undo.ts";
import { paths } from "../../shared/paths.ts";
import { usePageTitle } from "../../shared/use-page.ts";
import { NotFoundPage, QueryGate, useItemTrail } from "../shell/index.ts";
import { deleteReadyMadePage, ReadyMadeEditor, useReadyMadePage } from "../documents/index.ts";

/**
 * One ready-made page in its editor (DOC-06, UX §4.8): the same editor as a page of the documents, under its edit lock.
 * *Cancel* and a delete go back to the list; a delete offers *Undo*.
 */
export function ReadyMadePageScreen({ id }: { readonly id: string }) {
  const page = useReadyMadePage(id);
  const navigate = useNavigate();
  usePageTitle(page.data?.name ?? t("nav.ready-made-pages"));
  useItemTrail(paths.readyMadePages, page.data?.name);
  const back = () => {
    void navigate({ href: paths.readyMadePages });
  };
  return (
    <QueryGate error={page.error} data={page.data} notFound={<NotFoundPage />}>
      {() =>
        page.data === undefined ? null : (
          <Card heading={page.data.name} level={1}>
            <Suspense fallback={null}>
              <ReadyMadeEditor
                key={page.data.id}
                page={page.data}
                onDone={back}
                onDelete={() => {
                  const shown = page.data;
                  if (shown !== undefined) {
                    deleteReadyMadePage(shown).then(back, (error: unknown) => {
                      undoStore.offer({ message: messageOf(error) });
                    });
                  }
                }}
              />
            </Suspense>
          </Card>
        )
      }
    </QueryGate>
  );
}
