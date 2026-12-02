import { dataOf } from "@bugaboo/api-client";
import { useLayout } from "@bugaboo/ui";
import { useQuery } from "@tanstack/react-query";

import { api } from "../../shared/api.ts";
import { homeStartOf } from "../../shared/home-start.ts";
import { queryKeys } from "../../shared/query-keys.ts";

/**
 * The person's *Home*: their own dashboard, made at the first visit (ADR-0050, decision 6) with the
 * boxes this screen starts with; a *Home* that was made keeps its boxes.
 */
export function useHomeDashboard() {
  const start = homeStartOf(useLayout());
  return useQuery({
    queryKey: queryKeys.dashboards.home(),
    queryFn: async () =>
      dataOf(await api.client.GET("/api/v1/dashboards/home", { params: { query: { start } } })),
  });
}
