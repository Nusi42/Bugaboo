import type { SavedSearchActionProps } from "../search/index.ts";
import { StandingRuleDialog } from "./StandingRuleDialog.tsx";

/** *Make a standing rule* from the *More* menu of a saved search: the window starts with that search chosen. */
export function RuleWindow({ search, isOpen, onClose }: SavedSearchActionProps) {
  return (
    <StandingRuleDialog
      isOpen={isOpen}
      onOpenChange={(open) => {
        if (!open) {
          onClose();
        }
      }}
      start={{ search: search.id }}
      searchName={search.name}
    />
  );
}
