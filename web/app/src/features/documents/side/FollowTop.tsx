import { Alert, alertTone, Button, partOf, part } from "@bugaboo/ui";

import type { DocumentFollow } from "./follow.ts";

/** *Follow* at the top of the side of a page or file (UX §4.8); nothing for a folder. */
export function FollowTop({ follow }: { readonly follow: DocumentFollow }) {
  if (follow.following === undefined) {
    return null;
  }
  return (
    <div {...partOf(part.documentSideFollow)}>
      <Button isPending={follow.pending} aria-pressed={follow.following} onPress={follow.turn}>
        {follow.label}
      </Button>
      {follow.problem === undefined ? null : (
        <Alert tone={alertTone.danger}>{follow.problem}</Alert>
      )}
    </div>
  );
}
