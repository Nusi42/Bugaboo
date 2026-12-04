import { useId, type ReactNode } from "react";
import {
  FieldError,
  Input,
  Label,
  Text,
  TextArea,
  TextField as AriaTextField,
} from "react-aria-components";

import { autoComplete, type AutoComplete } from "./autocomplete.ts";
import { partOf } from "./parts.ts";
import { fieldKind, fieldShape, type FieldKind } from "./props.ts";
import { part } from "./tokens.ts";

/** Words of the HTML standard, not text for people. */
const inputTypes = { text: "text", password: "password" } as const;
const inputModes = { text: "text", email: "email" } as const;

/** The name of the slot of the help text, in the words of React Aria Components. */
const descriptionSlot = "description";

/** The hint of a field: its explanation or an example, read with the field. */
function Hint({ text }: { readonly text: ReactNode }) {
  return text === undefined ? null : (
    <Text slot={descriptionSlot} {...partOf(part.fieldDescription)}>
      {text}
    </Text>
  );
}

export interface TextFieldProps {
  /** The visible name of the field, already in the person's language. */
  readonly label: string;
  /** Help under the name, for example what the field is for; words, or words with lengths drawn in the code font. */
  readonly description?: ReactNode;
  /** The hint stands under the label and above the box (an example of what to type), not under the box. */
  readonly hintAbove?: boolean;
  /** What to say when the field is empty. Without it the field may be empty. */
  readonly requiredMessage?: string;
  /** What to say when an e-mail address has no `@`. Only for an `email` field. */
  readonly emailMessage?: string;
  /** A problem the server found with the value: shown under the field. */
  readonly errorMessage?: string | undefined;
  /**
   * A rule of the form beyond the field itself (the second box of a new password must say what the
   * first says): the problem in words, or `null` when the value is fine. It holds the form back
   * like an empty field does, and is said when the form is sent.
   */
  readonly check?: (text: string) => string | null;
  /** Called when the box loses the focus. */
  readonly onBlur?: () => void;
  /**
   * The name is there for screen readers and voice control only, for a field that stands in a row
   * that already names it (a row of the Details). Never the way to save room when the name matters
   * to everybody.
   */
  readonly hideLabel?: boolean;
  /**
   * What the field holds. An `email` address: the keyboard of a phone offers the @ sign, and the
   * value is checked. A `password`: the characters are hidden. `multiline`: more than one line (for
   * lists). Plain `text` is the default.
   */
  readonly kind?: FieldKind;
  /** What an empty box says quietly inside itself, in words (*Add a length*): for a box in a row of the Details. */
  readonly placeholder?: string;
  readonly name?: string;
  readonly value: string;
  readonly onChange: (value: string) => void;
  /** What the box counts, in words, beside it (*years*): the box holds the number only. */
  readonly unit?: string;
  /** What a password manager or the browser may fill in: one of `autoComplete`. */
  readonly autoComplete?: AutoComplete;
  /** The most characters the box takes: a limit of the server, from the generated client. */
  readonly maxLength?: number;
}

/**
 * The kind of input the browser draws: hidden characters, or plain text. Never the browser's own box
 * for a day, which writes the day in the format of the device, not the person's *Region*: a day is
 * typed as text in the person's date format (TXT-DATES).
 */
function typeOf(kind: FieldKind): (typeof inputTypes)[keyof typeof inputTypes] {
  return kind === fieldKind.password ? inputTypes.password : inputTypes.text;
}

/**
 * The browser's own check of an e-mail field speaks the language of the browser, not ours, so
 * the field is checked here and says what the message catalog says. The mobile keyboard for
 * e-mail addresses is asked for with `inputMode`.
 */
function problemOf(
  text: string,
  kind: FieldKind,
  requiredMessage: string | undefined,
  emailMessage: string | undefined,
  check: ((text: string) => string | null) | undefined,
): string | null {
  if (requiredMessage !== undefined && text.trim() === "") {
    return requiredMessage;
  }
  if (
    kind === fieldKind.email &&
    emailMessage !== undefined &&
    text.trim() !== "" &&
    !text.includes("@")
  ) {
    return emailMessage;
  }
  return check === undefined ? null : check(text);
}

/** What the box takes besides its text: what an empty box says. */
function inputAttributes(placeholder: string | undefined): Readonly<{ placeholder?: string }> {
  return placeholder === undefined ? {} : { placeholder };
}

/** The box with the words of what it counts beside it; the box alone when it counts nothing. */
function InputWithUnit({
  unit,
  unitId,
  children,
}: {
  readonly unit?: string | undefined;
  /** The ID of the words, which the box names as its description, so a screen reader says "2 years". */
  readonly unitId: string;
  readonly children: ReactNode;
}) {
  return unit === undefined ? (
    children
  ) : (
    <div {...partOf(part.fieldInputRow)}>
      {children}
      <span id={unitId} {...partOf(part.fieldUnit)}>
        {unit}
      </span>
    </div>
  );
}

/**
 * A label, a text box, help and a problem, tied together for screen readers. The help stands under
 * the box, so the boxes of a row start on one line however long the help is.
 */
export function TextField({
  label,
  description,
  hintAbove = false,
  requiredMessage,
  emailMessage,
  errorMessage,
  check,
  onBlur,
  hideLabel = false,
  kind = fieldKind.text,
  placeholder,
  name = "",
  value,
  onChange,
  unit,
  autoComplete: fill = autoComplete.off,
  maxLength,
}: TextFieldProps) {
  const unitId = useId();
  return (
    <AriaTextField
      {...partOf(part.field)}
      name={name}
      value={value}
      onChange={onChange}
      type={typeOf(kind)}
      inputMode={kind === fieldKind.email ? inputModes.email : inputModes.text}
      autoComplete={fill}
      {...(maxLength === undefined ? {} : { maxLength })}
      // Only a problem is passed on: `isInvalid={false}` would switch off the checks of the field.
      {...(errorMessage === undefined ? {} : { isInvalid: true })}
      {...(unit === undefined ? {} : { "aria-describedby": unitId })}
      {...(onBlur === undefined ? {} : { onBlur })}
      validate={(text) => problemOf(text, kind, requiredMessage, emailMessage, check)}
    >
      <Label {...partOf(hideLabel ? part.visuallyHidden : part.fieldLabel)}>{label}</Label>
      {hintAbove ? <Hint text={description} /> : null}
      {kind === fieldKind.multiline ? (
        <TextArea {...partOf(part.fieldInput, { variants: [fieldShape.multiline] })} rows={4} />
      ) : (
        <InputWithUnit unit={unit} unitId={unitId}>
          <Input {...partOf(part.fieldInput)} {...inputAttributes(placeholder)} />
        </InputWithUnit>
      )}
      {hintAbove ? null : <Hint text={description} />}
      <FieldError {...partOf(part.fieldError)}>{errorMessage}</FieldError>
    </AriaTextField>
  );
}
