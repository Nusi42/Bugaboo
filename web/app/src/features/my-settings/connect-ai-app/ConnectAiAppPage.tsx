import { t } from "@bugaboo/messages";
import { Card, cardLook, partOf, part, Tabs, useHoldWhileReading } from "@bugaboo/ui";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";

import { usePageTitle } from "../../../shared/use-page.ts";
import { appTabName, appTabs, connectionOptions, type AppTab } from "./connection.ts";
import { AppsOff, OnwardLinks } from "./Around.tsx";
import { Certificate } from "./Certificate.tsx";
import { Recipe } from "./Recipes.tsx";
import { ToCopy } from "./ToCopy.tsx";

/**
 * *My settings › Connect an AI app* (AI-20, AI-22, UX §4.13): the address of Bugaboo for AI apps, what to type in Claude
 * Code, Claude Desktop and other apps, what to do about a certificate Bugaboo created itself, and the way to the apps the
 * person allowed. The address is the one the sign-in of apps names, read from the server: never a key or a token.
 */
export function ConnectAiAppPage() {
  usePageTitle(t("connect-ai-app.title"));
  const connection = useQuery(connectionOptions());
  useHoldWhileReading(connection.isLoading);
  const [app, setApp] = useState<AppTab>("claude-code");
  const address = connection.data?.address ?? "";
  return (
    <div {...partOf(part.stack)}>
      <Card
        heading={t("connect-ai-app.title")}
        level={1}
        look={cardLook.pageHead}
        intro={t("connect-ai-app.intro")}
      />
      {connection.data?.apps_on === false ? <AppsOff /> : null}
      <Card heading={t("connect-ai-app.address")} intro={t("connect-ai-app.address-same")}>
        <ToCopy text={address} label={t("connect-ai-app.copy-address")} />
      </Card>
      <Card heading={t("connect-ai-app.apps")}>
        <Tabs
          label={t("connect-ai-app.apps")}
          tabs={appTabs.map((each) => ({ id: each, label: t(appTabName[each]) }))}
          selected={app}
          onSelect={setApp}
        >
          {(each) => <Recipe app={each} address={address} />}
        </Tabs>
      </Card>
      <Certificate />
      <OnwardLinks />
    </div>
  );
}
