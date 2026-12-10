import { t } from "@bugaboo/messages";
import { partOf, part } from "@bugaboo/ui";

import { formatSize } from "../../shared/file-size.ts";
import { unbroken } from "../../shared/format.ts";
import type { FileBody } from "./reads.ts";

/** A plain kind of a file for people, from its real type: *PDF*, *Text file* (as the server read it), *Picture* or just *File*. */
function kindOf(file: FileBody): string {
  if (file.media_type === "application/pdf") {
    return t("documents.file-kind.pdf");
  }
  if (file.plain_text) {
    return t("documents.file-kind.text");
  }
  return file.media_type.startsWith("image/")
    ? t("documents.file-kind.picture")
    : t("documents.file-kind.other");
}

/** What a file is: its name, its size and its type, in one line, and its preview when it has one. */
export function FileFacts({
  file,
  showPreview,
}: {
  readonly file: FileBody;
  readonly showPreview: boolean;
}) {
  return (
    <div {...partOf(part.stack)}>
      {showPreview && file.preview_url !== undefined && file.preview_url !== null ? (
        <img
          {...partOf(part.filesLarge)}
          src={file.preview_url}
          alt={t("files.preview-of", { name: file.name })}
        />
      ) : null}
      <span {...partOf(part.filesMeta)}>
        {t("documents.file-facts", {
          name: unbroken(file.name),
          size: formatSize(file.size),
          kind: kindOf(file),
        })}
      </span>
    </div>
  );
}
