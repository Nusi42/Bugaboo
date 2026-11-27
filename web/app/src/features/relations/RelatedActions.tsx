import { t } from "@bugaboo/messages";
import { Button, Link, partOf, part } from "@bugaboo/ui";
import { useNavigate } from "@tanstack/react-router";
import { useState } from "react";

import { issueMapAddress } from "../../shared/paths.ts";
import { useShortcuts } from "../../shared/use-shortcuts.ts";
import { AddRelation } from "./AddRelation.tsx";
import type { BlockProps } from "./relations.ts";

/**
 * *Add relation* where the person may add one, and the three steps behind it once it is pressed;
 * and *Show relation map* (UX §4.4), which everybody who sees the issue may open, also with the
 * key `m`.
 */
export function RelatedActions({
  readableId,
  mayChange,
}: BlockProps & { readonly mayChange: boolean }) {
  const [adding, setAdding] = useState(false);
  const navigate = useNavigate();
  // The key `m` (UX §8) does what *Show relation map* does, also while *Add relation* hides it.
  useShortcuts({
    "relation-map": () => {
      void navigate({ href: issueMapAddress(readableId) });
    },
  });
  if (adding) {
    return (
      <AddRelation
        readableId={readableId}
        onClose={() => {
          setAdding(false);
        }}
      />
    );
  }
  return (
    <div {...partOf(part.row)}>
      {mayChange ? (
        <Button
          onPress={() => {
            setAdding(true);
          }}
        >
          {t("related-issues.add")}
        </Button>
      ) : null}
      <Link href={issueMapAddress(readableId)} button>
        {t("relation-map.show")}
      </Link>
    </div>
  );
}
