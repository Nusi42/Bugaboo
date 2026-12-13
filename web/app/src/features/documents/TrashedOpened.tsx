import { t } from "@bugaboo/messages";
import { Alert, alertTone, Button, buttonLook } from "@bugaboo/ui";

import { messageOf } from "../../shared/errors.ts";
import { DocumentMain } from "./DocumentMain.tsx";
import type { DocumentShown } from "./documents.ts";
import { useRestoreFromTrash } from "./trash.ts";

/**
 * A folder, page or file that is in the trash, reached by an open window or a saved link (UX §4.8, ADR-0051, decision 11):
 * it says so and offers *Restore*, the one action, as the primary button to a person who may delete documents, and none of
 * what changes it or pins it. Once restored, the
 * screen reads it again and shows it as any other.
 */
export function TrashedOpened({ item }: { readonly item: DocumentShown }) {
  const restore = useRestoreFromTrash();
  return (
    <DocumentMain
      item={item}
      pinnable={false}
      actions={
        item.may_delete ? (
          <Button
            look={buttonLook.primary}
            isPending={restore.isPending}
            onPress={() => {
              restore.mutate({
                params: { path: { project: item.project.short_name, document: item.id } },
              });
            }}
          >
            {t("documents.trash.restore")}
          </Button>
        ) : null
      }
      body={
        <>
          <Alert tone={alertTone.warning}>{t("documents.trashed.notice")}</Alert>
          {restore.isError ? (
            <Alert tone={alertTone.danger}>{messageOf(restore.error)}</Alert>
          ) : null}
        </>
      }
    />
  );
}
