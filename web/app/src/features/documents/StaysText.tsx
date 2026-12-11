import { t } from "@bugaboo/messages";
import { partOf, part } from "@bugaboo/ui";

import { periodText } from "../settings/index.ts";

const DAYS_IN_YEAR = 365;

/**
 * How long the trash lists what it holds and, where the project keeps its documents longer than that (the period of the
 * project, not the organization's), that a deleted document is then still kept, out of sight, as ADR-0051 (11) says. Both
 * periods come with the page of the trash.
 */
export function StaysText({
  trashDays,
  keptYears,
}: {
  readonly trashDays: number | undefined;
  readonly keptYears: number | undefined;
}) {
  const longer =
    trashDays !== undefined && keptYears !== undefined && keptYears * DAYS_IN_YEAR > trashDays;
  return (
    <>
      {trashDays === undefined ? null : (
        <p {...partOf(part.muted)}>
          {t("documents.trash.stays", { period: periodText({ count: trashDays, unit: "days" }) })}
        </p>
      )}
      {longer ? (
        <p {...partOf(part.muted)}>
          {t("documents.trash.kept", { period: periodText({ count: keptYears, unit: "years" }) })}
        </p>
      ) : null}
    </>
  );
}
