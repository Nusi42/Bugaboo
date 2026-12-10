import { t } from "@bugaboo/messages";
import { Button, buttonLook, IconButton, iconName, partOf, part } from "@bugaboo/ui";
import { useId, type ReactNode } from "react";

import type { DocumentShown } from "./documents.ts";
import { sidePartOrder, useHiddenParts, type SidePart } from "./side-parts.ts";
import { sidePartName, sidePartView } from "./side-registry.ts";

/** One part of the side under its heading, with the button that hides it. */
function PartSection({
  which,
  onHide,
  children,
}: {
  readonly which: SidePart;
  readonly onHide: () => void;
  readonly children: ReactNode;
}) {
  const id = useId();
  const name = t(sidePartName[which]);
  return (
    <section {...partOf(part.documentSidePart)} aria-labelledby={id}>
      <div {...partOf(part.documentSideHead)}>
        <h2 id={id} {...partOf(part.documentSideTitle)}>
          {name}
        </h2>
        <IconButton
          icon={iconName.close}
          label={t("documents.hide", { part: name })}
          onPress={onHide}
        />
      </div>
      {children}
    </section>
  );
}

export interface InfoSideProps {
  readonly item: DocumentShown;
  /** What stands above the parts: *Follow*. */
  readonly top?: ReactNode;
}

/**
 * The side of an open document (UX §4.8): *Follow*, the contents of a page, its related issues, its own fields and its
 * versions, each of which the person can hide; a hidden part waits at the end with *Show …*, and the choice is kept in
 * this browser for the person.
 */
export function InfoSide({ item, top }: InfoSideProps) {
  const { hidden, turn } = useHiddenParts();
  const drawn = sidePartOrder.filter((which) => sidePartView(which, item.kind) !== undefined);
  const away = drawn.filter((which) => hidden.includes(which));
  return (
    <div {...partOf(part.documentSide)}>
      {top}
      {drawn
        .filter((which) => !hidden.includes(which))
        .map((which) => {
          const View = sidePartView(which, item.kind);
          return View === undefined ? null : (
            <PartSection
              key={which}
              which={which}
              onHide={() => {
                turn(which);
              }}
            >
              <View key={item.id} item={item} />
            </PartSection>
          );
        })}
      {away.length === 0 ? null : (
        <div {...partOf(part.documentSideShown)}>
          {away.map((which) => (
            <Button
              key={which}
              look={buttonLook.quiet}
              onPress={() => {
                turn(which);
              }}
            >
              {t("documents.show", { part: t(sidePartName[which]) })}
            </Button>
          ))}
        </div>
      )}
    </div>
  );
}
