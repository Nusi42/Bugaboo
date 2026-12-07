import { t } from "@bugaboo/messages";
import { partOf, part, ReadingHold } from "@bugaboo/ui";

import { keptScroll, scrollBox } from "../../shared/scroll-boxes.ts";
import { WrittenBy } from "../../shared/WrittenBy.tsx";
import { FormNotice } from "../layouts/index.ts";
import { DescriptionBlock } from "./DescriptionBlock.tsx";
import { historyId } from "./history-id.ts";
import { IssueBlockOf, SlotBlocks } from "./SlotBlocks.tsx";
import {
  issueBlocks,
  issueSlots,
  type IssueBlockProps,
  type IssueDetail,
  type IssueSlot,
} from "./slots.ts";

export interface IssueMainProps {
  readonly detail: IssueDetail;
  readonly address: string;
  /** The blocks of other packages get these. */
  readonly blocks: IssueBlockProps;
}

/**
 * The blocks of a slot, each in a section of the main column of its own: a thin line stands
 * between two sections, and a block with nothing to show leaves an empty section that takes no
 * room (UX §4.4).
 */
function SectionBlocks({
  slot,
  blocks,
}: {
  readonly slot: IssueSlot;
  readonly blocks: IssueBlockProps;
}) {
  return issueBlocks(slot).map((entry) => (
    <div key={entry.id} {...partOf(part.issueMainSection)}>
      <IssueBlockOf entry={entry} blocks={blocks} />
    </div>
  ));
}

/** The main column: the description, then what other packages put under it (UX §4.4). */
export function IssueMain({ detail, address, blocks }: IssueMainProps) {
  return (
    <div {...partOf(part.issueMain)} {...keptScroll(scrollBox.issueSections)}>
      <FormNotice form={blocks.form} />
      {blocks.form.shows("description") ? (
        <div {...partOf(part.issueMainSection)}>
          <DescriptionBlock
            // An editor of its own for each issue: the editor of one issue never saves into another.
            key={detail.issue.id ?? address}
            issue={detail.issue}
            address={address}
            html={detail.description_html}
            canChange={blocks.mask.changes("description")}
          />
          <WrittenBy mark={detail.description_written_by} />
        </div>
      ) : null}
      {/* The description comes with the issue; the sections under it come with reads of their own, and show once all
          are read, so none pushes another (UX §6.4). */}
      <ReadingHold>
        <SectionBlocks slot={issueSlots.agentWork} blocks={blocks} />
        <SectionBlocks slot={issueSlots.ownFieldSections} blocks={blocks} />
        <SectionBlocks slot={issueSlots.subIssues} blocks={blocks} />
        <SectionBlocks slot={issueSlots.relatedIssues} blocks={blocks} />
        <SectionBlocks slot={issueSlots.files} blocks={blocks} />
        <SectionBlocks slot={issueSlots.documents} blocks={blocks} />
        <section id={historyId} aria-label={t("history.title")} {...partOf(part.issueMainSection)}>
          <SlotBlocks slot={issueSlots.history} blocks={blocks} />
        </section>
      </ReadingHold>
    </div>
  );
}
