import { t } from "@bugaboo/messages";
import { Icon, iconName, iconSize, partOf, part } from "@bugaboo/ui";
import type { ReactNode } from "react";

import { formatDateTime } from "../../shared/format.ts";
import { personName } from "../../shared/person.ts";
import { useFolderPath, type DocumentShown } from "./documents.ts";

export interface DocumentHeadProps {
  readonly item: DocumentShown;
  /** What stands at the end of the title's line: *Edit*, *Follow*, *More*. */
  readonly actions?: ReactNode;
}

/**
 * The head of an open folder, page or file (UX §4.8): the folders it is in, who changed it last and when, and its name
 * as the heading of the page. The line of folders keeps its height while it is read, so nothing under it moves.
 */
export function DocumentHead({ item, actions }: DocumentHeadProps) {
  const path = useFolderPath(item.project.short_name, item);
  return (
    <header {...partOf(part.documentHead)}>
      <p {...partOf(part.documentHeadLine)}>
        {(path.data ?? []).map((step) => (
          <span key={step.id} {...partOf(part.documentHeadStep)}>
            {step.name}
            <Icon name={iconName.next} size={iconSize.small} />
          </span>
        ))}
        <span>
          {t("documents.changed-line", {
            who: personName(item.changed_by),
            when: formatDateTime(item.changed_at),
          })}
        </span>
      </p>
      <div {...partOf(part.documentHeadTitle)}>
        <h1 {...partOf(part.documentHeadName)}>{item.name}</h1>
        {actions}
      </div>
    </header>
  );
}
