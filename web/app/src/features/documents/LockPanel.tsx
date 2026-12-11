import { t } from "@bugaboo/messages";
import { Alert, alertTone, Button, buttonLook, ConfirmDialog, partOf, part } from "@bugaboo/ui";

import { messageOf } from "../../shared/errors.ts";
import { formatDateTime } from "../../shared/format.ts";
import { personName, personNameInside } from "../../shared/person.ts";
import type { FileLock } from "./reads.ts";
import { useFileLock } from "./file-lock.ts";
import { badgeText } from "./lock-badge.ts";
import type { DocumentShown } from "./documents.ts";

/** What the lock means for everybody: who may do what with the file, and until when at most. */
function ruleText(lock: FileLock): string {
  const end = formatDateTime(lock.ends_at);
  return lock.mine
    ? t("documents.lock.rule-mine", { end })
    : t("documents.lock.rule", { name: personNameInside(lock.holder), end });
}

/** *Unlock*: the holder's own lock ends at once; another person's asks first, and says the holder will be told. */
function UnlockButton({
  lock,
  busy,
  onUnlock,
}: {
  readonly lock: FileLock;
  readonly busy: boolean;
  readonly onUnlock: () => void;
}) {
  if (lock.mine) {
    return (
      <Button look={buttonLook.quiet} isPending={busy} onPress={onUnlock}>
        {t("documents.lock.unlock")}
      </Button>
    );
  }
  const holder = personName(lock.holder);
  return (
    <ConfirmDialog
      triggerLabel={t("documents.lock.unlock")}
      triggerLook={buttonLook.quiet}
      title={t("documents.lock.unlock-title")}
      text={t("documents.lock.unlock-text", { name: holder })}
      confirmLabel={t("documents.lock.unlock")}
      cancelLabel={t("common.cancel")}
      confirmDisabled={busy}
      onConfirm={onUnlock}
    />
  );
}

/**
 * The lock for editing of a file (DOC-07, M11-Q7): *Lock for editing* for a person who may change the file, or the badge
 * with who holds it, since when and how long it holds at most, with *Unlock* for its holder (and for a person with
 * *Delete documents*, after a question) and *Ask … to finish* for the others. Whether a choice is offered is the
 * server's word (`may_change`, `may_unlock`); this decides nothing.
 */
export function LockPanel({
  project,
  file,
}: {
  readonly project: string;
  readonly file: DocumentShown;
}) {
  const action = useFileLock(project, file);
  const lock = file.lock;
  return (
    <div {...partOf(part.stack)}>
      {action.error === null ? null : (
        <Alert tone={alertTone.danger}>{messageOf(action.error)}</Alert>
      )}
      {lock === undefined || lock === null ? (
        file.may_change ? (
          <div {...partOf(part.row)}>
            <Button isPending={action.busy} onPress={action.take}>
              {t("documents.lock.lock")}
            </Button>
          </div>
        ) : null
      ) : (
        <section {...partOf(part.documentsBadge)} aria-label={t("documents.lock.name")}>
          <span {...partOf(part.strong)}>{badgeText(lock)}</span>
          <span {...partOf(part.muted)}>{ruleText(lock)}</span>
          <div {...partOf(part.row)}>
            {lock.may_unlock ? (
              <UnlockButton lock={lock} busy={action.busy} onUnlock={action.end} />
            ) : null}
            {lock.mine ? null : (
              <Button isPending={action.busy} onPress={action.ask}>
                {t("documents.lock.ask", { name: personNameInside(lock.holder) })}
              </Button>
            )}
          </div>
          {action.asked ? (
            <span {...partOf(part.muted)}>
              {t("documents.lock.asked", { name: personNameInside(lock.holder) })}
            </span>
          ) : null}
        </section>
      )}
    </div>
  );
}
