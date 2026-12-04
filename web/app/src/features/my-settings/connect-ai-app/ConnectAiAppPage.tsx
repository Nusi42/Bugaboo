import { t } from "@bugaboo/messages";
import {
  Alert,
  alertTone,
  Card,
  cardLook,
  CopyButton,
  Link,
  partOf,
  part,
  Tabs,
  useHoldWhileReading,
} from "@bugaboo/ui";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";

import { paths } from "../../../shared/paths.ts";
import { usePermissions } from "../../../shared/use-me.ts";
import { mayOpen } from "../../../shared/places.ts";
import { usePageTitle } from "../../../shared/use-page.ts";
import { AI_APPS_DOCS } from "../../../shared/user-docs.ts";
import {
  appTabName,
  appTabs,
  claudeCodeCommand,
  claudeDesktopSettings,
  connectionOptions,
  type AppTab,
} from "./connection.ts";

/** A text to type or paste, with its button that copies it. */
function ToCopy({ text, label }: { readonly text: string; readonly label: string }) {
  return (
    <div {...partOf(part.stack)}>
      <code {...partOf(part.keyBox, { variants: ["small"] })}>{text}</code>
      <div {...partOf(part.row)}>
        <CopyButton text={text} label={label} copiedLabel={t("connect-ai-app.copied")} />
      </div>
    </div>
  );
}

/** What to do in Claude Code. */
function ClaudeCode({ address }: { readonly address: string }) {
  return (
    <div {...partOf(part.stack)}>
      <p {...partOf(part.text)}>{t("connect-ai-app.claude-code.add")}</p>
      <ToCopy text={claudeCodeCommand(address)} label={t("connect-ai-app.copy-command")} />
      <p {...partOf(part.text)}>{t("connect-ai-app.claude-code.sign-in")}</p>
    </div>
  );
}

/** What to do in Claude Desktop: a custom connector for a Bugaboo on the internet, else the bridge. */
function ClaudeDesktop({ address }: { readonly address: string }) {
  return (
    <div {...partOf(part.stack)}>
      <p {...partOf(part.text)}>{t("connect-ai-app.claude-desktop.cloud")}</p>
      <p {...partOf(part.text)}>{t("connect-ai-app.claude-desktop.local")}</p>
      <ToCopy text={claudeDesktopSettings(address)} label={t("connect-ai-app.copy-settings")} />
      <p {...partOf(part.text)}>{t("connect-ai-app.claude-desktop.sign-in")}</p>
    </div>
  );
}

/** What to do in another app that speaks MCP. */
function OtherApps() {
  return (
    <div {...partOf(part.stack)}>
      <p {...partOf(part.text)}>{t("connect-ai-app.other.text")}</p>
      <div {...partOf(part.row)}>
        <Link href={paths.accessKeys}>{t("nav.access-keys")}</Link>
      </div>
    </div>
  );
}

/** What to do in one app, for the address of this Bugaboo. */
function Recipe({ app, address }: { readonly app: AppTab; readonly address: string }) {
  if (app === "claude-code") {
    return <ClaudeCode address={address} />;
  }
  return app === "claude-desktop" ? <ClaudeDesktop address={address} /> : <OtherApps />;
}

/** Said when AI apps are off: an administrator gets the way to the switch, everybody else whom to ask. */
function AppsOff() {
  const may = mayOpen(paths.ai, usePermissions());
  return (
    <Alert tone={alertTone.warning}>
      <span>{t(may ? "connect-ai-app.off-admin" : "connect-ai-app.off")}</span>
      {may ? <Link href={paths.ai}>{t("connect-ai-app.switch-on")}</Link> : null}
    </Alert>
  );
}

/**
 * *My settings › Connect an AI app* (AI-20, AI-22, UX §4.13): the address of Bugaboo for AI apps, what to type in Claude
 * Code, Claude Desktop and other apps, what to do about a certificate Bugaboo made itself, and the way to the apps the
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
      <Card heading={t("connect-ai-app.certificate")}>
        <p {...partOf(part.text)}>{t("connect-ai-app.certificate.text")}</p>
        <ToCopy
          text={t("connect-ai-app.certificate.command", {
            file: t("connect-ai-app.certificate.file"),
          })}
          label={t("connect-ai-app.copy-command")}
        />
        <p {...partOf(part.text)}>{t("connect-ai-app.certificate.other")}</p>
      </Card>
      <div {...partOf(part.row)}>
        <Link href={paths.connectedApps}>{t("connect-ai-app.connected")}</Link>
        <Link href={AI_APPS_DOCS} external>
          {t("connect-ai-app.docs")}
        </Link>
      </div>
    </div>
  );
}
