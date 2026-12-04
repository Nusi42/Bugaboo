import { t } from "@bugaboo/messages";
import { Card, cardLook, partOf, part, useHoldWhileReading } from "@bugaboo/ui";
import { useQuery } from "@tanstack/react-query";

import { usePageTitle } from "../../../shared/use-page.ts";
import { QueryGate } from "../../shell/index.ts";
import { connectionOptions } from "./connection.ts";
import { OnwardLinks } from "./Around.tsx";
import { ConnectionCards } from "./ConnectionCards.tsx";

/**
 * *My settings › Connect an AI app* (AI-20, AI-22, UX §4.13): the address of Bugaboo for AI apps, what to type in Claude
 * Code, Claude Desktop and other apps, what to do about a certificate Bugaboo created itself, and the way to the apps the
 * person allowed. The address is the one the sign-in of apps names, read from the server: never a key or a token.
 */
export function ConnectAiAppPage() {
  usePageTitle(t("connect-ai-app.title"));
  const connection = useQuery(connectionOptions());
  useHoldWhileReading(connection.isLoading);
  return (
    <div {...partOf(part.stack)}>
      <Card
        heading={t("connect-ai-app.title")}
        level={1}
        look={cardLook.pageHead}
        intro={t("connect-ai-app.intro")}
      />
      {/* Read first: nothing to copy before the address is there, and a failed read says why. */}
      <QueryGate error={connection.error} data={connection.data}>
        {(shown) => <ConnectionCards connection={shown} />}
      </QueryGate>
      <OnwardLinks />
    </div>
  );
}
