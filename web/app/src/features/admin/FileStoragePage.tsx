import type { Schema } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import {
  Alert,
  alertTone,
  Button,
  buttonLook,
  Card,
  CopyButton,
  partOf,
  part,
  useHoldWhileReading,
} from "@bugaboo/ui";

import { api } from "../../shared/api.ts";
import { messageOf } from "../../shared/errors.ts";
import { usePageTitle } from "../../shared/use-page.ts";
import { fileStoreNames, otherStore } from "./file-storage.ts";

type Store = Schema<"FileStoreKind">;

/** *Check now*: writes, reads and deletes a small file in the store, changing nothing else. */
function CheckNow() {
  const checkNow = api.query.useMutation("post", "/api/v1/admin/file-storage/check-now");
  const works = checkNow.data?.works;
  return (
    <>
      <div {...partOf(part.row)}>
        <Button
          look={buttonLook.quiet}
          isPending={checkNow.isPending}
          onPress={() => {
            checkNow.mutate({});
          }}
        >
          {t("file-storage.check-now")}
        </Button>
      </div>
      {works === true ? <Alert tone={alertTone.success}>{t("file-storage.works")}</Alert> : null}
      {works === false ? <Alert tone={alertTone.danger}>{t("file-storage.fails")}</Alert> : null}
      {checkNow.isError ? <Alert tone={alertTone.danger}>{messageOf(checkNow.error)}</Alert> : null}
    </>
  );
}

/** Which store holds the files, *Check now*, and the command that moves them, to copy. */
function Storage({ store }: { readonly store: Store }) {
  const command = t("file-storage.move-command", { store: otherStore[store] });
  return (
    <div {...partOf(part.stack)}>
      <p {...partOf(part.text)}>{t("file-storage.held-in", { store: t(fileStoreNames[store]) })}</p>
      <CheckNow />
      <p {...partOf(part.text)}>{t("file-storage.move")}</p>
      <code {...partOf(part.keyBox, { variants: ["small"] })}>{command}</code>
      <div {...partOf(part.row)}>
        <CopyButton
          text={command}
          label={t("file-storage.copy")}
          copiedLabel={t("file-storage.copied")}
        />
      </div>
    </div>
  );
}

/** *Organization settings › System › File storage* (ATT-06, ADR-0052 decision 10). */
export function FileStoragePage() {
  usePageTitle(t("nav.file-storage"));
  const storage = api.query.useQuery("get", "/api/v1/admin/file-storage");
  useHoldWhileReading(storage.isLoading);
  return (
    <div {...partOf(part.stack)}>
      <Card heading={t("nav.file-storage")} level={1} intro={t("file-storage.intro")} />
      <Card heading={t("file-storage.heading")}>
        {storage.isError ? <Alert tone={alertTone.danger}>{messageOf(storage.error)}</Alert> : null}
        {storage.data === undefined ? null : <Storage store={storage.data.store} />}
      </Card>
    </div>
  );
}
