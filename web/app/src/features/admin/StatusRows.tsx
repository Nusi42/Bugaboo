import type { Schema } from "@bugaboo/api-client";
import { t, type MessageKey } from "@bugaboo/messages";
import { Alert, alertTone, partOf, part } from "@bugaboo/ui";
import type { ReactNode } from "react";

import { splitUptime } from "../../shared/clock.ts";
import { daysUntil, formatDate, formatDateTime } from "../../shared/format.ts";
import { fileStoreNames } from "./file-storage.ts";
import { LogStatus } from "./LogStatus.tsx";
import { WaitingFilesNote } from "./WaitingFiles.tsx";
import {
  CERTIFICATE_WARNING_DAYS,
  hasReadFailures,
  hasStoppedRemovals,
  type HostPart,
  openHostParts,
  openParts,
  previewChildOpen,
  serverNow,
  unknownHostParts,
  unknownParts,
} from "./status.ts";

type State = Schema<"ServerStatusBody">;

const databaseKinds: Readonly<Record<State["database"]["kind"], MessageKey>> = {
  "built-in": "server-status.database.built-in",
  sqlite: "server-status.database.sqlite",
  postgres: "server-status.database.postgres",
};

/** One line of the status: what it is, and what it says. */
function Fact({ term, children }: { readonly term: string; readonly children: ReactNode }) {
  return (
    <div {...partOf(part.fact)}>
      <dt {...partOf(part.term)}>{term}</dt>
      <dd {...partOf(part.adminDetail)}>{children}</dd>
    </div>
  );
}

const partNames: Readonly<Record<keyof State["data_folder_open"], MessageKey>> = {
  folder: "data-folder.part.folder",
  database: "data-folder.part.database",
  files: "data-folder.part.files",
  backups: "data-folder.part.backups",
  setup_code_file: "data-folder.part.setup-code-file",
};

const hostPartNames: Readonly<Record<HostPart, MessageKey>> = {
  program: "host.part.program",
  settings_file: "host.part.settings-file",
  tls_key: "host.part.tls-key",
};

/** Parts under a sentence that says why they are listed. */
function Parts<K extends string>({
  parts,
  names,
  heading,
}: {
  readonly parts: readonly K[];
  readonly names: Readonly<Record<K, MessageKey>>;
  readonly heading: string;
}) {
  return (
    <>
      <Alert tone={alertTone.warning}>{heading}</Alert>
      <ul {...partOf(part.list)}>
        {parts.map((piece) => {
          const name: MessageKey = names[piece];
          return <li key={piece}>{t(name)}</li>;
        })}
      </ul>
    </>
  );
}

interface RightsProps<K extends string> {
  readonly opened: readonly K[];
  readonly unknown: readonly K[];
  readonly names: Readonly<Record<K, MessageKey>>;
  readonly closed: string;
  readonly open: string;
}

/** What other accounts on this computer can open or change, or that nothing is. */
function Rights<K extends string>({ opened, unknown, names, closed, open }: RightsProps<K>) {
  if (opened.length === 0 && unknown.length === 0) {
    return <span>{closed}</span>;
  }
  return (
    <>
      {opened.length === 0 ? null : <Parts parts={opened} names={names} heading={open} />}
      {unknown.length === 0 ? null : (
        <Parts parts={unknown} names={names} heading={t("server-status.data-folder.unknown")} />
      )}
    </>
  );
}

interface CertificateProps {
  readonly certificate: State["certificate"];
  readonly nowMs: number;
}

/** The state of the HTTPS certificate: how long it is valid, in words. */
function Certificate({ certificate, nowMs }: CertificateProps) {
  if (certificate === null || certificate === undefined) {
    return <span>{t("server-status.certificate.none")}</span>;
  }
  const date = formatDate(certificate.expires_at);
  const days = daysUntil(certificate.expires_at, nowMs);
  if (days < 0) {
    return (
      <Alert tone={alertTone.danger}>{t("server-status.certificate.expired", { date })}</Alert>
    );
  }
  if (days < CERTIFICATE_WARNING_DAYS) {
    return (
      <Alert tone={alertTone.warning}>{t("server-status.certificate.soon", { date, days })}</Alert>
    );
  }
  return <span>{t("server-status.certificate.valid", { date, days })}</span>;
}

/**
 * Who besides the server can change its program and settings, and whether the child that makes
 * previews is shut in less than fully.
 */
function HostRights({ open }: { readonly open: State["host_open"] }) {
  return (
    <>
      <Rights
        opened={openHostParts(open)}
        unknown={unknownHostParts(open)}
        names={hostPartNames}
        closed={t("server-status.host.closed")}
        open={t("server-status.host.open")}
      />
      {previewChildOpen(open) ? (
        <Alert tone={alertTone.warning}>{t("server-status.host.preview-child")}</Alert>
      ) : null}
    </>
  );
}

/** Which file storage holds the files, and the files read back with other bytes (ADR-0052). */
function FileStorage({ state }: { readonly state: State }) {
  return (
    <>
      <span>{t(fileStoreNames[state.file_storage.store])}</span>
      {hasReadFailures(state) ? (
        <Alert tone={alertTone.danger}>
          {t("server-status.files.read-failures", { count: state.file_storage.read_failures })}
        </Alert>
      ) : null}
    </>
  );
}

/** Whether removals of people stopped before they were finished (ADR-0044, decision 6). */
function Removals({ state }: { readonly state: State }) {
  return hasStoppedRemovals(state) ? (
    <Alert tone={alertTone.warning}>
      {t("server-status.removals.stopped", { count: state.removals_stopped })}
    </Alert>
  ) : (
    <span>{t("server-status.removals.none-stopped")}</span>
  );
}

/** Whether files wait for their virus check, how many and why (ADR-0052, decision 4). */
function FilesWaiting({ waiting }: { readonly waiting: State["files_waiting"] }) {
  return waiting.count === 0 ? (
    <span>{t("server-status.virus-check.none-waiting")}</span>
  ) : (
    <WaitingFilesNote waiting={waiting} />
  );
}

/** The facts of the files: where they are kept, and the files that wait for their virus check. */
function FileFacts({ state }: { readonly state: State }) {
  return (
    <>
      <Fact term={t("server-status.files")}>
        <FileStorage state={state} />
      </Fact>
      <Fact term={t("server-status.virus-check")}>
        <FilesWaiting waiting={state.files_waiting} />
      </Fact>
    </>
  );
}

/** The facts of the server: version, running time, database, certificate and security log. */
export function StatusRows({ state }: { readonly state: State }) {
  return (
    <dl {...partOf(part.facts)}>
      <Fact term={t("server-status.version")}>{state.version}</Fact>
      <Fact term={t("server-status.running")}>
        <span>{t("server-status.uptime", splitUptime(state.uptime_seconds))}</span>
        <span {...partOf(part.muted)}>
          {t("server-status.started", { when: formatDateTime(state.started_at) })}
        </span>
      </Fact>
      <Fact term={t("server-status.database")}>
        <span>{t(databaseKinds[state.database.kind])}</span>
        {state.database.ok ? (
          <span>{t("server-status.database.ok")}</span>
        ) : (
          <Alert tone={alertTone.danger}>{t("server-status.database.failed")}</Alert>
        )}
        {state.database.certificate_unchecked ? (
          <Alert tone={alertTone.warning}>
            {t("server-status.database.certificate-unchecked")}
          </Alert>
        ) : null}
      </Fact>
      <Fact term={t("server-status.certificate")}>
        <Certificate certificate={state.certificate} nowMs={serverNow(state)} />
      </Fact>
      <Fact term={t("server-status.log")}>
        <LogStatus log={state.security_log} />
      </Fact>
      <Fact term={t("server-status.data-folder")}>
        <Rights
          opened={openParts(state.data_folder_open)}
          unknown={unknownParts(state.data_folder_open)}
          names={partNames}
          closed={t("server-status.data-folder.closed")}
          open={t("server-status.data-folder.open")}
        />
      </Fact>
      <Fact term={t("server-status.host")}>
        <HostRights open={state.host_open} />
      </Fact>
      <FileFacts state={state} />
      <Fact term={t("server-status.removals")}>
        <Removals state={state} />
      </Fact>
    </dl>
  );
}
