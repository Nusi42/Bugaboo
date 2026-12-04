import { t } from "@bugaboo/messages";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";

import { doNothing } from "../../shared/do-nothing.ts";
import { CompactCell } from "./CompactCell.tsx";
import type { FieldLevelCode } from "./levels.ts";

const levels: readonly FieldLevelCode[] = ["hidden", "can-see", "can-change"];
const label = t("access.cell-label", { subject: "Cost center", role: "Contributor" });

function cellOf(level: FieldLevelCode, yours: FieldLevelCode): string {
  return renderToStaticMarkup(
    <CompactCell
      label={label}
      levels={levels}
      levelName={(each) => t(`field-level.${each}`)}
      markName={(each) => (each === "can-see" ? t("access.mark-see") : t("access.mark-change"))}
      cell={{ role: "contributor", level, origin: { kind: "role-own" } }}
      yours={yours}
      onChange={doNothing}
    />,
  );
}

describe("ux_wide a compact cell of a matrix (UX §5.2)", () => {
  it("shows the short mark and names the field, the role and the level in full", () => {
    const markup = cellOf("can-see", "can-change");
    expect(markup).toContain(`>${t("access.mark-see")}<`);
    expect(markup).toContain(label);
    expect(markup).toContain(t("field-level.can-see"));
  });

  it("is a mark without a choice when the person may set no other level", () => {
    const markup = cellOf("hidden", "hidden");
    expect(markup).not.toContain("<button");
    expect(markup).toContain(t("field-level.hidden"));
  });

  it("says the words in full in visually hidden text, with no aria-label and no trailing space", () => {
    const markup = cellOf("can-see", "can-change");
    expect(markup).not.toContain("aria-label");
    expect(markup).toContain('data-part="visually-hidden"');
    expect(markup).toContain(
      `>${t("access.compact-cell", { cell: label, level: t("field-level.can-see") })}<`,
    );
  });
});
