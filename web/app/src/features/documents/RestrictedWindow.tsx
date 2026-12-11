import { useQuery } from "@tanstack/react-query";

import { documentQuery } from "./documents.ts";
import { RestrictedFailed } from "./RestrictedFailed.tsx";
import { RestrictedForm } from "./RestrictedForm.tsx";

/**
 * *Restricted* of a folder or a document (DOC-03, M11-Q1): the groups whose people see it and what is inside it, and for a
 * folder *Never sent to AI*. Offered only to a person who decides who has which role in the project; the folder or
 * document is read as it is now, so the window starts from what is set. It narrows and never gives more: the server
 * refuses a group the folder above does not have, in words. No group takes the restriction away.
 */
export function RestrictedWindow({
  project,
  id,
  onClose,
}: {
  readonly project: string;
  readonly id: string;
  readonly onClose: () => void;
}) {
  // Read again when the window opens, whatever the screen holds of the document: the form starts from that read only.
  const read = useQuery({ ...documentQuery(project, id), staleTime: 0, refetchOnMount: "always" });
  if (read.isError) {
    return <RestrictedFailed error={read.error} onClose={onClose} />;
  }
  return read.isFetchedAfterMount && read.data !== undefined ? (
    <RestrictedForm project={project} read={read.data} onClose={onClose} />
  ) : null;
}
