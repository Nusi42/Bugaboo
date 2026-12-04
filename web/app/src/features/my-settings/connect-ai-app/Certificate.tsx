import { t } from "@bugaboo/messages";
import { Button, Card, partOf, part } from "@bugaboo/ui";
import { useQuery } from "@tanstack/react-query";

import { usePermissions } from "../../../shared/use-me.ts";
import { ownCertificateFile, ownCertificateOptions } from "./connection.ts";
import { ToCopy } from "./ToCopy.tsx";

/**
 * What to do about a certificate Bugaboo created itself. An administrator (*Change organization settings*) sees where
 * the file is on the server and downloads it; everybody else asks an administrator for it. Only the public certificate.
 */
export function Certificate() {
  const administrator = usePermissions().includes("change-organization-settings");
  const own = useQuery({ ...ownCertificateOptions(), enabled: administrator, retry: false });
  const path = own.data?.path;
  return (
    <Card heading={t("connect-ai-app.certificate")}>
      {path === undefined ? (
        <p {...partOf(part.text)}>{t("connect-ai-app.certificate.text")}</p>
      ) : (
        <>
          <p {...partOf(part.text)}>{t("connect-ai-app.certificate.admin", { path })}</p>
          <div {...partOf(part.row)}>
            <Button
              onPress={() => {
                window.location.assign(ownCertificateFile);
              }}
            >
              {t("connect-ai-app.certificate.download")}
            </Button>
          </div>
        </>
      )}
      <ToCopy
        text={t("connect-ai-app.certificate.command", {
          file: t("connect-ai-app.certificate.file"),
        })}
        label={t("connect-ai-app.copy-command")}
      />
      <p {...partOf(part.text)}>{t("connect-ai-app.certificate.other")}</p>
    </Card>
  );
}
