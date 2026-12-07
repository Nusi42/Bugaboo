import { t } from "@bugaboo/messages";
import { partOf, part } from "@bugaboo/ui";

import { formatSize } from "../../shared/file-size.ts";
import { unbroken } from "../../shared/format.ts";
import type { FileBody } from "./reads.ts";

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
          type: file.media_type,
        })}
      </span>
    </div>
  );
}
