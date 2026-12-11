import { t } from "@bugaboo/messages";
import { Checkbox, partOf, part } from "@bugaboo/ui";

/**
 * *Never sent to AI* of a folder, set apart from the groups by a line. Only a restricted folder can be kept from AI, so
 * the choice is off, and says so, until a group is chosen.
 */
export function KeptFromAi({
  restricted,
  isSelected,
  onChange,
}: {
  /** Whether at least one group is chosen. */
  readonly restricted: boolean;
  readonly isSelected: boolean;
  readonly onChange: (on: boolean) => void;
}) {
  return (
    <div {...partOf(part.documentsOption)}>
      <Checkbox
        label={t("documents.restricted.kept-from-ai")}
        isSelected={isSelected && restricted}
        isDisabled={!restricted}
        onChange={onChange}
      />
      {restricted ? null : (
        <p {...partOf(part.muted)}>{t("documents.restricted.kept-needs-group")}</p>
      )}
    </div>
  );
}
