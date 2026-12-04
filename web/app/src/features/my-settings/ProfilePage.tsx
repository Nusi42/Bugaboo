import { t } from "@bugaboo/messages";
import { Card } from "@bugaboo/ui";

import { useMe } from "../../shared/use-me.ts";
import { usePageTitle } from "../../shared/use-page.ts";
import { EmailRow } from "./EmailRow.tsx";
import { NameRow } from "./NameRow.tsx";

/**
 * *My settings › Profile* (PRIV-06, ADR-0044, decision 9): the person's name, changed at once with
 * *Undo*, and their e-mail address, changed through a link sent to the new address.
 */
export function ProfilePage() {
  usePageTitle(t("profile.title"));
  const me = useMe();
  return (
    <Card heading={t("profile.title")} level={1} intro={t("profile.intro")}>
      {me === undefined ? null : (
        <>
          <NameRow name={me.name} />
          <EmailRow email={me.email} />
        </>
      )}
    </Card>
  );
}
