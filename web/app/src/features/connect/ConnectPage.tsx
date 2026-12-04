import { t } from "@bugaboo/messages";
import { Card, DelayedSkeleton, partOf, part } from "@bugaboo/ui";
import { useLocation } from "@tanstack/react-router";
import { useQuery } from "@tanstack/react-query";

import { api } from "../../shared/api.ts";
import { useKeptError } from "../../shared/use-kept-error.ts";
import { usePageTitle } from "../../shared/use-page.ts";
import { ConnectForm } from "./ConnectForm.tsx";
import { Refused } from "./Refused.tsx";
import { connectRequestOf, type ConnectRequest } from "./request.ts";

export interface ConnectPageProps {
  /** What the app put in the address. */
  readonly request: ConnectRequest;
}

/**
 * *Connect an app* (AI-22, M7-Q3): an AI app wants to work with the account. The page says which app,
 * what it may do and where it comes back to, and asks *Allow* or *Cancel*. The server checks the
 * request again when the person answers, so nothing here decides what the app may do.
 */
export function ConnectPage({ request }: ConnectPageProps) {
  usePageTitle(t("connect.page"));
  const options = api.query.queryOptions("get", "/api/v1/oauth/authorization", {
    params: { query: request },
  });
  const seen = useQuery(options);
  const refused = useKeptError({ queryKey: options.queryKey, data: seen.data, error: seen.error });
  return (
    <div {...partOf(part.stack)}>
      <Card
        heading={
          seen.data === undefined
            ? t("connect.page")
            : t("connect.title", { app: seen.data.app_name })
        }
        level={1}
      >
        {seen.isPending && refused === null ? <DelayedSkeleton /> : null}
        {refused === null ? null : <Refused error={refused} />}
        {seen.data === undefined ? null : (
          <ConnectForm
            request={request}
            asked={seen.data.asked}
            webAddress={seen.data.web_address ?? null}
            app={seen.data.app_name}
          />
        )}
      </Card>
    </div>
  );
}

/** The page at its address: what the app put in the address is the request. */
export function ConnectScreen() {
  const search = useLocation().searchStr;
  return <ConnectPage request={connectRequestOf(search)} />;
}
