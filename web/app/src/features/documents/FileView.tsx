import { t } from "@bugaboo/messages";
import { Button, buttonLook, partOf, part } from "@bugaboo/ui";
import { useState } from "react";

import { CheckNote } from "../files/index.ts";
import { freshDownloadLink, type FileBody } from "./reads.ts";
import { FileFacts } from "./FileFacts.tsx";
import { LockPanel } from "./LockPanel.tsx";
import { UploadWindow } from "./UploadWindow.tsx";
import type { DocumentShown } from "./documents.ts";

/** *Download*: the link of the file is read again just before. */
function DownloadButton({
  project,
  file,
}: {
  readonly project: string;
  readonly file: DocumentShown;
}) {
  return (
    <Button
      look={buttonLook.primary}
      aria-label={t("documents.download-named", { name: file.name })}
      onPress={() => {
        void freshDownloadLink(project, file.id).then((link) => {
          if (link !== undefined) {
            window.location.assign(link);
          }
        });
      }}
    >
      {t("documents.download")}
    </Button>
  );
}

/** The buttons of a file: *Download* when its check lets it be given, and *Upload new version* for who may change it. */
function FileActions({
  project,
  file,
  body,
}: {
  readonly project: string;
  readonly file: DocumentShown;
  readonly body: FileBody;
}) {
  const [uploading, setUploading] = useState(false);
  return (
    <div {...partOf(part.row)}>
      {body.given ? <DownloadButton project={project} file={file} /> : null}
      {file.versions.may_new_version ? (
        <Button
          look={buttonLook.quiet}
          onPress={() => {
            setUploading(true);
          }}
        >
          {t("documents.upload.open")}
        </Button>
      ) : null}
      {uploading ? (
        <UploadWindow
          project={project}
          into={{ document: file.id, holdsLock: file.lock?.mine === true }}
          title={t("documents.upload.title", { name: file.name })}
          onClose={() => {
            setUploading(false);
          }}
        />
      ) : null}
    </div>
  );
}

/**
 * A file of the documents (DOC-02, DOC-07, ATT-05): what it is with its preview, why it cannot be given while its virus
 * check waits or held it back, the lock for editing with its badge, *Download* and *Upload new version*. The server
 * decides what is offered (`versions.may_new_version`, `given`, the lock); nothing is worked out here.
 */
export function FileView({
  project,
  file,
}: {
  readonly project: string;
  readonly file: DocumentShown;
}) {
  const body = file.file;
  if (body === undefined || body === null) {
    return null;
  }
  return (
    <div {...partOf(part.stack)}>
      <FileFacts file={body} showPreview={body.given} />
      <CheckNote check={body.check} />
      <LockPanel project={project} file={file} />
      <FileActions project={project} file={file} body={body} />
    </div>
  );
}
