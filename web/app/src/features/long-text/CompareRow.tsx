import { t } from "@bugaboo/messages";
import { ChoiceGroup, partOf, part } from "@bugaboo/ui";

import { MarkedWords } from "../../shared/MarkedWords.tsx";
import type { CompareRow as Row, Side } from "../../shared/text-compare.ts";

export interface CompareRowProps {
  readonly row: Row;
  /** The place in both texts, from 1. */
  readonly number: number;
  readonly side: Side;
  readonly onPick: (side: Side) => void;
}

/** One paragraph of *Compare and save*: the same on both sides, or the two side by side with a choice. */
export function CompareRow({ row, number, side, onPick }: CompareRowProps) {
  return (
    <fieldset {...partOf(part.textCompareRow)}>
      <legend {...partOf(part.muted)}>{t("issues.compare-paragraph", { number })}</legend>
      {row.same ? (
        <div {...partOf(part.textCompareChoice, { variants: ["full"] })}>
          <p {...partOf(part.textCompareParagraph)}>{row.mine}</p>
        </div>
      ) : (
        <>
          <div {...partOf(part.textCompareChoice)}>
            <span {...partOf(part.hint)}>{t("issues.compare-theirs")}</span>
            <MarkedWords text={row.theirs} other={row.mine} gone />
          </div>
          <div {...partOf(part.textCompareChoice)}>
            <span {...partOf(part.hint)}>{t("issues.compare-mine")}</span>
            <MarkedWords text={row.mine} other={row.theirs} />
          </div>
          <div {...partOf(part.textCompareChoice, { variants: ["full"] })}>
            <ChoiceGroup
              legend={t("issues.compare-keep", { number })}
              choices={[
                { value: "theirs", label: t("issues.compare-theirs") },
                { value: "mine", label: t("issues.compare-mine") },
              ]}
              value={side}
              onChange={onPick}
            />
          </div>
        </>
      )}
    </fieldset>
  );
}
