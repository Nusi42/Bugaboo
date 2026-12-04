import { t } from "@bugaboo/messages";
import {
  Alert,
  alertTone,
  autoComplete,
  Button,
  fieldKind,
  Form,
  SubmitButton,
  TextField,
  partOf,
  part,
} from "@bugaboo/ui";
import { useState } from "react";

import { api } from "../../shared/api.ts";
import { codeOf, messageOf } from "../../shared/errors.ts";
import { CurrentPasswordField } from "../../shared/fields.tsx";

/** What the server said to a new address, in words: e-mail is off, or another problem. */
function problemWords(error: unknown): string {
  return codeOf(error) === "auth.wrong-credentials"
    ? t("profile.wrong-password")
    : messageOf(error);
}

interface EmailFormProps {
  /** Called with the address a link went to. */
  readonly onSent: (address: string) => void;
  readonly onCancel: () => void;
}

/** The new address and the password, asked again; a link goes to the new address. */
function EmailForm({ onSent, onCancel }: EmailFormProps) {
  const [address, setAddress] = useState("");
  const [password, setPassword] = useState("");
  const ask = api.query.useMutation("post", "/api/v1/me/e-mail-change", {
    onSuccess: () => {
      onSent(address.trim());
    },
  });
  return (
    <Form
      onSubmit={() => {
        ask.mutate({ body: { new_email: address.trim(), password } });
      }}
    >
      <TextField
        label={t("profile.new-e-mail")}
        kind={fieldKind.email}
        autoComplete={autoComplete.email}
        requiredMessage={t("error.field.required")}
        value={address}
        onChange={setAddress}
      />
      <CurrentPasswordField value={password} onChange={setPassword} />
      {ask.isError ? <Alert tone={alertTone.danger}>{problemWords(ask.error)}</Alert> : null}
      <div {...partOf(part.row)}>
        <SubmitButton isPending={ask.isPending}>{t("profile.send-link")}</SubmitButton>
        <Button onPress={onCancel}>{t("common.cancel")}</Button>
      </div>
    </Form>
  );
}

/**
 * The e-mail address and the way to change it: a link goes to the new address, and the old one
 * counts until it is opened.
 */
export function EmailRow({ email }: { readonly email: string }) {
  const [open, setOpen] = useState(false);
  const [sentTo, setSentTo] = useState<string | null>(null);
  return (
    <div {...partOf(part.formSection)}>
      <h2 {...partOf(part.formSectionTitle)}>{t("profile.e-mail")}</h2>
      {/* The address is changed through its link, not in place, but stands where a value changed in
          place stands, so the gap under its heading is the one under *Name*. */}
      <span {...partOf(part.inPlaceText)}>{email}</span>
      {sentTo === null ? null : (
        <Alert tone={alertTone.info}>{t("profile.link-sent", { address: sentTo })}</Alert>
      )}
      {open ? (
        <EmailForm
          onSent={(address) => {
            setSentTo(address);
            setOpen(false);
          }}
          onCancel={() => {
            setOpen(false);
          }}
        />
      ) : (
        <div {...partOf(part.row)}>
          <Button
            onPress={() => {
              setOpen(true);
              setSentTo(null);
            }}
          >
            {t("profile.change-e-mail")}
          </Button>
        </div>
      )}
    </div>
  );
}
