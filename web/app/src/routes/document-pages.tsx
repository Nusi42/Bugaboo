import { createRoute, lazyRouteComponent } from "@tanstack/react-router";
import type { ReactNode } from "react";

import { paths, routeParam } from "../shared/paths.ts";
import { useAddressPart } from "./address-part.ts";
import { appRoute } from "./layouts.tsx";
import { loadsScreen } from "./preload.ts";

// The documents are a chunk of their own: the first page does not bring them (PERF-BUNDLE).
const DocumentsScreen = lazyRouteComponent(
  async () => (await import("../features/documents/index.ts")).loadDocumentsPage(),
  "DocumentsPage",
);

const DocumentSearchScreen = lazyRouteComponent(
  async () => (await import("../features/documents/index.ts")).loadDocumentSearchPage(),
  "DocumentSearchPage",
);

/** *Search documents* over every project the person sees, `/search/documents` (DOC-05). */
export const searchDocumentsRoute = createRoute({
  getParentRoute: () => appRoute,
  path: paths.searchDocuments,
  loader: loadsScreen(DocumentSearchScreen),
  component: function SearchDocuments() {
    return <DocumentSearchScreen />;
  },
});

const TrashScreen = lazyRouteComponent(
  async () => (await import("../features/documents/index.ts")).loadTrashPage(),
  "TrashPage",
);

/** The documents section with what the address names open in it; nothing before the project is in the address. */
function useDocumentsAt(): ReactNode {
  const project = useAddressPart(routeParam.project);
  const document = useAddressPart(routeParam.document);
  const name = useAddressPart(routeParam.name);
  return project === undefined ? null : (
    <DocumentsScreen address={project} document={document} name={name} />
  );
}

/** The documents of a project, `/p/WEB/docs`: its folders at the top, and nothing open yet (UX §4.8). */
export const projectDocumentsRoute = createRoute({
  getParentRoute: () => appRoute,
  path: paths.projectDocuments,
  loader: loadsScreen(DocumentsScreen),
  component: function Documents() {
    return useDocumentsAt();
  },
});

/** The trash of a project's documents, `/p/WEB/docs/trash`. */
export const projectDocumentsTrashRoute = createRoute({
  getParentRoute: () => appRoute,
  path: paths.projectDocumentsTrash,
  loader: loadsScreen(TrashScreen),
  component: function ProjectDocumentsTrash() {
    const project = useAddressPart(routeParam.project);
    return project === undefined ? null : <TrashScreen address={project} />;
  },
});

/**
 * A folder, page or file by its random address alone, `/p/WEB/docs/K7Q2X`: the page puts the name of now after it,
 * without a new entry in the history of the browser (ADR-0051, decision 2).
 */
export const documentRoute = createRoute({
  getParentRoute: () => appRoute,
  path: paths.document,
  loader: loadsScreen(DocumentsScreen),
  component: function DocumentById() {
    return useDocumentsAt();
  },
});

/** A folder, page or file with its name, `/p/WEB/docs/K7Q2X/login-flow`; only the ID counts. */
export const documentNamedRoute = createRoute({
  getParentRoute: () => appRoute,
  path: paths.documentNamed,
  loader: loadsScreen(DocumentsScreen),
  component: function DocumentByName() {
    return useDocumentsAt();
  },
});
