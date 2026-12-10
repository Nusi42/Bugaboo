import { paths } from "./paths.ts";

/**
 * The same address with another short name of its project: `/p/OLD/docs/K7Q2X/login-flow` with `NEW` is
 * `/p/NEW/docs/K7Q2X/login-flow`, the rest kept. An address outside a project is given back as it is. Its own module,
 * so the first page does not bring it (PERF-BUNDLE).
 */
export function withProjectShortName(address: string, shortName: string): string {
  const [, first, , ...rest] = address.split("/");
  return first === paths.project.split("/")[1]
    ? ["", first, encodeURIComponent(shortName), ...rest].join("/")
    : address;
}
