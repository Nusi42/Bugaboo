import { t } from "@bugaboo/messages";
import { Card, Tabs } from "@bugaboo/ui";
import { useState } from "react";

import { AppsOff } from "./Around.tsx";
import { Certificate } from "./Certificate.tsx";
import { appTabName, appTabs, type AppTab, type Connection } from "./connection.ts";
import { Recipe } from "./Recipes.tsx";
import { ToCopy } from "./ToCopy.tsx";

/** What the page shows once the connection is read: the address, what to type in each app, and the certificate. */
export function ConnectionCards({ connection }: { readonly connection: Connection }) {
  const [app, setApp] = useState<AppTab>("claude-code");
  return (
    <>
      {connection.apps_on ? null : <AppsOff />}
      <Card heading={t("connect-ai-app.address")} intro={t("connect-ai-app.address-same")}>
        <ToCopy text={connection.address} label={t("connect-ai-app.copy-address")} />
      </Card>
      <Card heading={t("connect-ai-app.apps")}>
        <Tabs
          label={t("connect-ai-app.apps")}
          tabs={appTabs.map((each) => ({ id: each, label: t(appTabName[each]) }))}
          selected={app}
          onSelect={setApp}
        >
          {(each) => <Recipe app={each} address={connection.address} />}
        </Tabs>
      </Card>
      {/* Only a server that created its certificate itself has one to tell apps about. */}
      {connection.own_certificate ? <Certificate /> : null}
    </>
  );
}
