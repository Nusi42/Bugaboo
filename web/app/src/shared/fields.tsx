import { t } from "@bugaboo/messages";
import { Alert, alertTone, autoComplete, fieldKind, TextField } from "@bugaboo/ui";
import { useState } from "react";

import { messageOf } from "./errors.ts";

export interface FieldProps {
  readonly value: string;
  readonly onChange: (value: string) => void;
}

/** The name other people see. */
export function NameField({ value, onChange }: FieldProps) {
  return (
    <TextField
      label={t("field.name")}
      description={t("field.name-help")}
      autoComplete={autoComplete.name}
      requiredMessage={t("error.field.required")}
      value={value}
      onChange={onChange}
    />
  );
}

/** The e-mail address that is used to sign in. */
export function EmailField({ value, onChange }: FieldProps) {
  return (
    <TextField
      label={t("field.email")}
      kind={fieldKind.email}
      autoComplete={autoComplete.email}
      requiredMessage={t("error.field.required")}
      emailMessage={t("validation.email")}
      value={value}
      onChange={onChange}
    />
  );
}

export interface NewPasswordFieldProps extends FieldProps {
  /** What the server found wrong with the password: too short, or too common. */
  readonly problem?: string | undefined;
  /** The name of the first box; *Password* when not given. */
  readonly label?: string;
  /** What the second box holds. */
  readonly again: string;
  readonly onAgainChange: (value: string) => void;
}

/**
 * A password to choose, typed twice, with the rule in words. The second box holds the form back
 * while it differs from the first, and says so once it has lost the focus or the form is sent,
 * never on each key (AUTH-01).
 */
export function NewPasswordField({
  value,
  onChange,
  problem,
  label = t("field.password"),
  again,
  onAgainChange,
}: NewPasswordFieldProps) {
  const [left, setLeft] = useState(false);
  const notSame = t("error.password.not-the-same");
  return (
    <>
      <TextField
        label={label}
        description={t("field.password-help")}
        kind={fieldKind.password}
        autoComplete={autoComplete.newPassword}
        requiredMessage={t("error.field.required")}
        errorMessage={problem}
        value={value}
        onChange={(next) => {
          setLeft(false);
          onChange(next);
        }}
      />
      <TextField
        label={t("field.password-again")}
        kind={fieldKind.password}
        autoComplete={autoComplete.newPassword}
        requiredMessage={t("error.field.required")}
        check={(text) => (text === value ? null : notSame)}
        errorMessage={left && again !== "" && again !== value ? notSame : undefined}
        value={again}
        onChange={(next) => {
          setLeft(false);
          onAgainChange(next);
        }}
        onBlur={() => {
          setLeft(true);
        }}
      />
    </>
  );
}

export interface CurrentPasswordFieldProps extends FieldProps {
  /** The name of the field; *Your password* when not given. */
  readonly label?: string;
  /** What the password is asked for, under the field; the usual words when not given, none for `null`. */
  readonly help?: string | null;
  /** What the server answered when the request failed; none before or after a success. */
  readonly failure?: unknown;
}

/**
 * The person's own password, typed again before something that could lock them out or let a thief
 * in, and what went wrong when the server refused: the one field for a key, a passkey, a removal and
 * every other such step (architecture §12).
 */
export function CurrentPasswordField({
  value,
  onChange,
  label = t("field.confirm-password"),
  help = t("field.confirm-password-help"),
  failure,
}: CurrentPasswordFieldProps) {
  return (
    <>
      <TextField
        label={label}
        description={help ?? undefined}
        kind={fieldKind.password}
        autoComplete={autoComplete.currentPassword}
        requiredMessage={t("error.field.required")}
        value={value}
        onChange={onChange}
      />
      {failure === null || failure === undefined ? null : (
        <Alert tone={alertTone.danger}>{messageOf(failure)}</Alert>
      )}
    </>
  );
}
