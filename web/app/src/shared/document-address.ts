import { addressInProject, paths, routeParam } from "./paths.ts";

/**
 * The words of a name as they stand at the end of the address of a document: small letters and digits joined by `-`
 * (*Login flow* is `login-flow`). Only the ID before it counts; the name only reads well (ADR-0051, decision 2).
 */
export function nameInAddress(name: string): string {
  const words = name
    .normalize("NFKD")
    .replaceAll(/\p{Mark}/gu, "")
    .toLowerCase()
    .split(/[^\p{Letter}\p{Number}]+/u)
    .filter((word) => word !== "");
  return words.length === 0 ? "-" : words.join("-");
}

/** The address of a folder, page or file of a project's documents, `/p/WEB/docs/K7Q2X/login-flow`. */
export function documentAddress(shortName: string, id: string, name: string): string {
  return addressInProject(paths.documentNamed, shortName)
    .replace(`$${routeParam.document}`, encodeURIComponent(id))
    .replace(`$${routeParam.name}`, encodeURIComponent(nameInAddress(name)));
}
