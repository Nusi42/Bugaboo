import { t } from "@bugaboo/messages";
import { Alert, alertTone, autoComplete, fieldKind, TextField } from "@bugaboo/ui";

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
}

/** A password to choose, with the rule in words. */
export function NewPasswordField({ value, onChange, problem }: NewPasswordFieldProps) {
  return (
    <TextField
      label={t("field.password")}
      description={t("field.password-help")}
      kind={fieldKind.password}
      autoComplete={autoComplete.newPassword}
      requiredMessage={t("error.field.required")}
      errorMessage={problem}
      value={value}
      onChange={onChange}
    />
  );
}

export interface CurrentPasswordFieldProps extends FieldProps {
  /** What the password is asked for, under the field; the usual words when not given. */
  readonly help?: string;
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
  help = t("field.confirm-password-help"),
  failure,
}: CurrentPasswordFieldProps) {
  return (
    <>
      <TextField
        label={t("field.confirm-password")}
        description={help}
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
