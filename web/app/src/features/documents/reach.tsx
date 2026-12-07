import { PinButton, pinKind } from "../pins/index.ts";
import { entryKind, type DocumentShown } from "./documents.ts";

/** The pin kind of an open folder, page or file. */
function pinKindOf(kind: DocumentShown["kind"]) {
  if (kind === entryKind.folder) {
    return pinKind.folder;
  }
  return kind === entryKind.page ? pinKind.page : pinKind.file;
}

/** *Pin to sidebar* and *Unpin* of an open folder, page or file (CFG-05, UX §4.8). */
export function ReachDocument({ item }: { readonly item: DocumentShown }) {
  return (
    <PinButton kind={pinKindOf(item.kind)} target={item.id} project={item.project.short_name} />
  );
}
