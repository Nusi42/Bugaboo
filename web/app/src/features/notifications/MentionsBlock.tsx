import type { Schema } from "@bugaboo/api-client";
import { t, type MessageKey } from "@bugaboo/messages";
import { Card, cardLook, Link } from "@bugaboo/ui";

import { paths } from "../../shared/paths.ts";
import { NotificationEntries } from "./NotificationEntries.tsx";

/** What the block lists, and what it says when there is none. */
const mentions: Schema<"NotificationTab"> = "mentions";
const none: MessageKey = "notifications.nothing-mentions";

/** How many mentions the start page asks for: the newest few. */
const SHOWN = 5;

/**
 * *Mentions* on the start page (UX §4.1, ADR-0050, decision 6): where somebody mentioned the person in a comment or a
 * page, the unread first and then the newest, from the notifications that exist. A fixed block above the boxes of the person's dashboard.
 * Everything else is on the page of notifications.
 */
export function MentionsBlock() {
  return (
    <Card heading={t("notifications.filter.mentions")} look={cardLook.block}>
      <NotificationEntries filter={mentions} newest={SHOWN} unreadFirst nothing={none} />
      <Link href={paths.notifications}>{t("notifications.show-all")}</Link>
    </Card>
  );
}
