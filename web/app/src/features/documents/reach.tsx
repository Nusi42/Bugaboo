import { PinButton, pinKind } from "../pins/index.ts";
import { useRecordOpen } from "../../shared/recently-opened.ts";
import { entryKind, type DocumentShown } from "./documents.ts";

/** The pin kind of an open folder, page or file. */
function pinKindOf(kind: DocumentShown["kind"]) {
  if (kind === entryKind.folder) {
    return pinKind.folder;
  }
  return kind === entryKind.page ? pinKind.page : pinKind.file;
}

/**
 * *Pin to sidebar* and *Unpin* of an open folder, page or file (CFG-05, UX §4.8). It also tells the server that a page
 * or file was opened, for *Recently opened* (CFG-03); a folder is not one of those.
 */
export function ReachDocument({ item }: { readonly item: DocumentShown }) {
  const project = item.project.short_name;
  useRecordOpen(
    item.kind === entryKind.folder ? undefined : { kind: "document", target: item.id, project },
  );
  return <PinButton kind={pinKindOf(item.kind)} target={item.id} project={project} />;
}
