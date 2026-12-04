import type { ReactNode } from "react";

import { orderedRegistry, type Ordered } from "../../shared/ordered-registry.ts";
import type { SavedSearch } from "./saved-searches.ts";

/** What the window of an action beside a saved search gets: the search, and whether it is open. */
export interface SavedSearchActionProps {
  readonly search: SavedSearch;
  readonly isOpen: boolean;
  readonly onClose: () => void;
}

/**
 * Something done with a saved search that opens a window of its own (the standing rule of an agent,
 * M7 WP-12): an entry of its *More* menu (R6), with the window it opens.
 */
export interface SavedSearchAction extends Ordered {
  /** The words of the entry. */
  readonly label: () => string;
  /** Whether this person may do it with this search; every one when left out. */
  readonly offeredFor?: (search: SavedSearch) => boolean;
  /** The window the entry opens; it is drawn only while it is open. */
  readonly window: (props: SavedSearchActionProps) => ReactNode;
}

const entries = orderedRegistry<SavedSearchAction>();

/** Puts an action into the *More* menu of every saved search. An action with the same `id` replaces the old one. */
export const addSavedSearchAction = entries.add;

/** The actions of the *More* menu of a saved search, in their order. */
export const savedSearchActions = entries.all;
