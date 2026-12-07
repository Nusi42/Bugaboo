import { t } from "@bugaboo/messages";
import { Icon, iconName, iconSize, partOf, part } from "@bugaboo/ui";

/** The quiet mark of a restricted folder or document in the tree, for the people who see it; screen readers read *Restricted*. */
export function RestrictedMark() {
  return (
    <span {...partOf(part.muted)}>
      <Icon name={iconName.lock} size={iconSize.small} />
      <span {...partOf(part.visuallyHidden)}>{t("documents.restricted.mark")}</span>
    </span>
  );
}
