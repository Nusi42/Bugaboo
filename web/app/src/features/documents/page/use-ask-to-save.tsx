import type { DocumentShown } from "../documents.ts";
import { useSection } from "../section.ts";
import { SaveNoteWindow } from "./SaveNoteWindow.tsx";
import type { PageText } from "./use-page-text.ts";

/** *Save* of a page: it asks for the *Change note* first (UX §4.8), from beside the name or from the bar of a phone. */
export function useAskToSave(item: DocumentShown, page: PageText): () => void {
  const section = useSection();
  return () => {
    section.show((close) => (
      <SaveNoteWindow name={item.name} onSave={page.saveWithNote} onClose={close} />
    ));
  };
}
