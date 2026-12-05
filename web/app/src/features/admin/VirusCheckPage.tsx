import type { Schema } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import {
  Alert,
  alertTone,
  Button,
  buttonLook,
  Card,
  ConfirmDialog,
  partOf,
  part,
  Switch,
  TextField,
  useHoldWhileReading,
} from "@bugaboo/ui";
import { useState } from "react";

import { api } from "../../shared/api.ts";
import { messageOf } from "../../shared/errors.ts";
import { refreshVirusCheck } from "../../shared/query-keys.ts";
import { usePageTitle } from "../../shared/use-page.ts";
import { problemText, useVirusCheck, type VirusCheck } from "./virus-check.ts";
import { WaitingFilesNote } from "./WaitingFiles.tsx";

type ScannerAnswer = Schema<"ScannerAnswerBody">;

/** What *Check now* found: the version the scanner reported, or why it did not answer. */
function Answer({ answer }: { readonly answer: ScannerAnswer | undefined }) {
  const version = answer?.version ?? null;
  const problem = answer?.problem ?? null;
  if (version !== null) {
    return <Alert tone={alertTone.success}>{t("virus-check.answered", { version })}</Alert>;
  }
  return problem === null ? null : (
    <Alert tone={alertTone.warning}>
      {t("virus-check.not-answered", { why: problemText(problem) })}
    </Alert>
  );
}

/** *Check now*: asks the scanner at the address for its version, changing nothing. */
function CheckNow({ address }: { readonly address: string }) {
  const checkNow = api.query.useMutation("post", "/api/v1/admin/virus-check/check-now");
  return (
    <>
      <Button
        look={buttonLook.quiet}
        isPending={checkNow.isPending}
        onPress={() => {
          checkNow.mutate({ body: { address } });
        }}
      >
        {t("virus-check.check-now")}
      </Button>
      <Answer answer={checkNow.data} />
      {checkNow.isError ? <Alert tone={alertTone.danger}>{messageOf(checkNow.error)}</Alert> : null}
    </>
  );
}

/** *Save*: switching off while files wait asks first, with their number. */
function SaveButton({
  waiting,
  pending,
  onSave,
}: {
  readonly waiting: number;
  readonly pending: boolean;
  readonly onSave: (letThrough?: number) => void;
}) {
  return waiting > 0 ? (
    <ConfirmDialog
      triggerLabel={t("common.save")}
      title={t("virus-check.let-through-title", { count: waiting })}
      text={t("virus-check.let-through-text")}
      confirmLabel={t("virus-check.let-through")}
      cancelLabel={t("common.cancel")}
      confirmLook={buttonLook.danger}
      onConfirm={() => {
        onSave(waiting);
      }}
    />
  ) : (
    <Button
      look={buttonLook.primary}
      isPending={pending}
      onPress={() => {
        onSave();
      }}
    >
      {t("common.save")}
    </Button>
  );
}

/** The switch, the address, *Check now* and *Save*. */
function CheckForm({ check }: { readonly check: VirusCheck }) {
  const saved = check.address ?? "";
  const [on, setOn] = useState(saved !== "");
  const [address, setAddress] = useState(saved);
  const change = api.query.useMutation("put", "/api/v1/admin/virus-check", {
    onSuccess: refreshVirusCheck,
  });
  // Switching off a check that is on lets the waiting files through: that is asked first.
  const lettingThrough = !on && saved !== "" ? check.waiting.count : 0;
  return (
    <div {...partOf(part.stack)}>
      <Switch label={t("setting.files.virus-check.name")} isSelected={on} onChange={setOn} />
      {on ? (
        <TextField
          label={t("virus-check.address")}
          description={t("virus-check.address-help")}
          value={address}
          onChange={setAddress}
        />
      ) : null}
      <div {...partOf(part.row)}>
        {on ? <CheckNow address={address} /> : null}
        <SaveButton
          waiting={lettingThrough}
          pending={change.isPending}
          onSave={(letThrough) => {
            change.mutate({
              body: {
                address: on ? address : "",
                let_through: letThrough ?? null,
                version: check.version,
              },
            });
          }}
        />
      </div>
      {change.isError ? <Alert tone={alertTone.danger}>{messageOf(change.error)}</Alert> : null}
      {change.isSuccess ? <Alert tone={alertTone.success}>{t("virus-check.saved")}</Alert> : null}
    </div>
  );
}

/** *Organization settings › System › Virus check* (ATT-05, ADR-0052). */
export function VirusCheckPage() {
  usePageTitle(t("nav.virus-check"));
  const check = useVirusCheck();
  useHoldWhileReading(check.isLoading);
  return (
    <div {...partOf(part.stack)}>
      <Card heading={t("nav.virus-check")} level={1} intro={t("virus-check.intro")} />
      <Card heading={t("setting.files.virus-check.name")}>
        {check.isError ? <Alert tone={alertTone.danger}>{messageOf(check.error)}</Alert> : null}
        {check.data === undefined ? null : (
          <>
            <CheckForm key={check.data.address ?? ""} check={check.data} />
            <WaitingFilesNote waiting={check.data.waiting} />
          </>
        )}
      </Card>
    </div>
  );
}
