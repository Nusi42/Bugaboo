import { assistantTools } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";

import type { Proposal } from "./assistant.ts";
import { ProposalCard } from "./ProposalCard.tsx";
import { inputText, useApplyProposal } from "./use-apply-proposal.ts";

/**
 * One proposal of the assistant as its card. The card draws it; applying and discarding are
 * `useApplyProposal`, so a card of another source (a standing rule) can be drawn the same way.
 */
export function AssistantProposal({ proposal }: { readonly proposal: Proposal }) {
  const control = useApplyProposal(proposal);
  const project = inputText(proposal.input, "project");
  // A new page is about no issue; a new issue names its project.
  const subject =
    project === undefined
      ? undefined
      : proposal.tool === assistantTools.createPage
        ? t("assistant.card.new-page", { project })
        : t("assistant.card.new-issue", { project });
  return (
    <ProposalCard
      issue={
        proposal.tool === assistantTools.createPage ? undefined : inputText(proposal.input, "issue")
      }
      subject={subject}
      changes={control.changes}
      state={control.state}
      onApply={control.apply}
      onDiscard={control.discard}
      onUndo={control.undo}
    />
  );
}
