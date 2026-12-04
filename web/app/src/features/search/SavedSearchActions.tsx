import { t } from "@bugaboo/messages";
import { ActionMenu, Button, useLayout } from "@bugaboo/ui";
import { useState } from "react";

import { PinButton, pinKind } from "../pins/index.ts";
import { savedSearchActions, type SavedSearchAction } from "./saved-search-actions.ts";
import type { SavedSearch } from "./saved-searches.ts";
import { SearchMailWindow } from "./SearchMailWindow.tsx";
import { ShareWindow } from "./ShareWindow.tsx";

/** *Share*, for the person who made the search, and *E-mail me this search*, for everyone who may open it. */
const ownActions: readonly SavedSearchAction[] = [
  {
    id: "share",
    order: 0,
    label: () => t("common.share"),
    offeredFor: (search) => search.mine,
    window: ShareWindow,
  },
  { id: "mail-me", order: 1, label: () => t("search.mail-me"), window: SearchMailWindow },
];

/**
 * The buttons beside a saved search: *Pin to sidebar*, and on a computer one *More* menu (R6: one
 * main action per area) with *Share* for the person who made it, *E-mail me this search* for everyone who may open
 * it, and what other areas add (a standing rule). Each entry opens its window.
 */
export function SavedSearchActions({ search }: { readonly search: SavedSearch }) {
  const [open, setOpen] = useState<string | undefined>();
  const phone = useLayout() === "phone";
  const offered = [...ownActions, ...savedSearchActions()].filter(
    (action) => action.offeredFor?.(search) ?? true,
  );
  const close = (): void => {
    setOpen(undefined);
  };
  return (
    <>
      <PinButton kind={pinKind.savedSearch} target={search.id} />
      {phone ? (
        // On a phone they stand in the foot of the sheet *Filters*, under each other: there is room
        // for each, and a menu over the sheet would be a sheet over a sheet.
        offered.map((action) => (
          <Button
            key={action.id}
            onPress={() => {
              setOpen(action.id);
            }}
          >
            {action.label()}
          </Button>
        ))
      ) : (
        <ActionMenu
          label={t("issues.more")}
          cancelLabel={t("common.cancel")}
          actions={offered.map((action) => ({
            id: action.id,
            label: action.label(),
            onAction: () => {
              setOpen(action.id);
            },
          }))}
        />
      )}
      {offered.map((action) =>
        open === action.id ? (
          <action.window key={action.id} search={search} isOpen onClose={close} />
        ) : null,
      )}
    </>
  );
}
