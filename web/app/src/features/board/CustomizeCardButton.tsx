import type { Schema } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { ActionMenu, Button, buttonLook } from "@bugaboo/ui";
import { useNavigate } from "@tanstack/react-router";

import { layoutsAddress, paths } from "../../shared/paths.ts";
import { mayOpen } from "../../shared/places.ts";
import { projectPages } from "../../shared/project-pages.ts";
import { usePermissions } from "../../shared/use-me.ts";
import { useOwnProjectPermissions } from "../../shared/use-own-permissions.ts";

export interface CustomizeCardButtonProps {
  /** The projects of the cards the board shows: the layout *Card* of a card is found in its project. */
  readonly projects: readonly Schema<"ProjectRef">[];
}

/** The address of the layout *Card* of a project, or of the whole organization without one. */
function cardLayout(shortName?: string): string {
  return layoutsAddress(shortName, { form: "card" });
}

/** *Customize › Card* that opens one place's layout *Card*. */
function CardButton({ shortName }: { readonly shortName?: string }) {
  const navigate = useNavigate();
  return (
    <Button
      look={buttonLook.quiet}
      onPress={() => {
        void navigate({ href: cardLayout(shortName) });
      }}
    >
      {t("board.customize-card")}
    </Button>
  );
}

/**
 * *Customize › Card*: the way to the layout *Card* (UX §4.6), for a person who may change the
 * layouts of the whole organization, or else of the projects of the cards (M10-F94): one project
 * opens its layouts, several are offered by their names.
 */
export function CustomizeCardButton({ projects }: CustomizeCardButtonProps) {
  const everywhere = mayOpen(paths.layouts, usePermissions());
  const held = useOwnProjectPermissions(everywhere ? [] : projects.map((project) => project.id));
  const navigate = useNavigate();
  if (everywhere) {
    return <CardButton />;
  }
  const needs = projectPages.layouts.needs;
  const mine = projects.filter(
    (project) => needs !== null && held.get(project.id)?.includes(needs) === true,
  );
  const [only, ...more] = mine;
  if (only === undefined) {
    return null;
  }
  if (more.length === 0) {
    return <CardButton shortName={only.short_name} />;
  }
  return (
    <ActionMenu
      label={t("board.customize-card")}
      look={buttonLook.quiet}
      actions={mine.map((project) => ({
        id: project.id,
        label: project.name,
        onAction: () => {
          void navigate({ href: cardLayout(project.short_name) });
        },
      }))}
    />
  );
}
