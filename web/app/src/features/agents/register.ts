import { t } from "@bugaboo/messages";
import { createElement, lazy, Suspense } from "react";

import { addSavedSearchAction, type SavedSearchActionProps } from "../search/index.ts";

// Loaded when the window is first opened, so the first page stays small (coding-standards section 6).
const LazyWindow = lazy(async () => {
  const loaded = await import("./RuleWindow.tsx");
  return { default: loaded.RuleWindow };
});

/** Puts *Make a standing rule* into the *More* menu of every saved search (UX §4.17). Called once when the app starts. */
export function registerAgents(): void {
  addSavedSearchAction({
    id: "standing-rule",
    order: 10,
    label: () => t("agents.rule-new"),
    window: (props: SavedSearchActionProps) =>
      createElement(Suspense, { fallback: null }, createElement(LazyWindow, props)),
  });
}
