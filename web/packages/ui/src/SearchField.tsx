import { useEffect, useRef } from "react";
import { Input, Label, SearchField as AriaSearchField } from "react-aria-components";

import { FieldHint } from "./FieldHint.tsx";

import { Icon } from "./Icon.tsx";
import { iconName } from "./icons.ts";
import { IconButton } from "./IconButton.tsx";
import { partOf } from "./parts.ts";
import { iconSize } from "./props.ts";
import { part } from "./tokens.ts";

export interface SearchFieldProps {
  /** The visible name of the box, already in the person's language. */
  readonly label: string;
  readonly value: string;
  readonly onChange: (value: string) => void;
  /** The name of the button that empties the box. */
  readonly clearLabel: string;
  /** What the box is for, shown while it is empty: "Search issues and settings". */
  readonly placeholder?: string;
  /** What the box finds, in a whole sentence, for screen readers only: the hint is too short to say it. */
  readonly description?: string;
  /** Another label stands over the box already (the legend of a picker): this one is for screen readers only. */
  readonly hideLabel?: boolean;
  /** The box takes the focus when it appears (a search that opens over the page). */
  readonly focusOnAppear?: boolean;
  /** The box cannot be typed in now; it keeps its place. */
  readonly isDisabled?: boolean;
}

/** A box to type a search in, with a button that empties it. */
export function SearchField({
  label,
  value,
  onChange,
  clearLabel,
  placeholder,
  description,
  hideLabel = false,
  focusOnAppear = false,
  isDisabled = false,
}: SearchFieldProps) {
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (focusOnAppear) {
      input.current?.focus();
    }
  }, [focusOnAppear]);
  return (
    <AriaSearchField
      {...partOf(part.field)}
      value={value}
      onChange={onChange}
      isDisabled={isDisabled}
    >
      <Label {...partOf(hideLabel ? part.visuallyHidden : part.fieldLabel)}>{label}</Label>
      <FieldHint text={description} hidden />
      <div {...partOf(part.searchFieldBox)}>
        <Icon name={iconName.search} size={iconSize.small} />
        <Input
          ref={input}
          {...partOf(part.searchFieldInput)}
          {...(placeholder === undefined ? {} : { placeholder })}
        />
        {/* The place of the clear mark is kept while the box is empty, so the box does not narrow under
            the text when the first letter brings the mark (M5 exit F-A7: the end of the text hid). */}
        <span {...partOf(part.searchFieldClear)}>
          {value === "" || isDisabled ? null : (
            <ClearButton
              label={clearLabel}
              onPress={() => {
                onChange("");
              }}
            />
          )}
        </span>
      </div>
    </AriaSearchField>
  );
}

function ClearButton({ label, onPress }: { readonly label: string; readonly onPress: () => void }) {
  return <IconButton icon={iconName.close} label={label} onPress={onPress} />;
}
