import { t } from "@bugaboo/messages";
import { Link, partOf, part } from "@bugaboo/ui";

import { paths } from "../../../shared/paths.ts";
import { claudeCodeCommand, claudeDesktopSettings, type AppTab } from "./connection.ts";
import { ToCopy } from "./ToCopy.tsx";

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
export function Recipe({ app, address }: { readonly app: AppTab; readonly address: string }) {
  if (app === "claude-code") {
    return <ClaudeCode address={address} />;
  }
  return app === "claude-desktop" ? <ClaudeDesktop address={address} /> : <OtherApps />;
}
