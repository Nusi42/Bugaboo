/**
 * Issue chips while typing (DOC-04, ADR-0011 amendment 2026-12-04, decision 4). An issue ID the
 * person types or pastes becomes a chip node at once, found by the one rule of an ID in
 * `bb-markdown` (`issue_ids`); the chip shows the ID at once, and its status and title when the
 * server answers for the reader. An ID the reader may not see stays plain text. Nothing moves while
 * a chip waits: the ID is drawn the same in every state, and only the status comes after it.
 */
import { Node } from "@tiptap/core";
import type { Node as PmNode } from "@tiptap/pm/model";
import { Listeners, part, partOf, type PartAttributes } from "@bugaboo/ui";

import type { Attrs } from "./editor-schema.generated.ts";
import { specOf } from "./spec.ts";

/** What the reader may see of an issue a chip names: its status and its title. */
export interface ChipFacts {
  /** The group of the status, which gives the pill its color. */
  readonly group: "not-started" | "in-progress" | "done";
  /** The word of the status. */
  readonly status: string;
  readonly title: string;
}

/** What the server said about IDs of chips: the facts of each issue the reader sees, `null` for one that stays text. */
export type ChipAnswers = Readonly<Partial<Record<string, ChipFacts | null>>>;

/**
 * Asks the server about the IDs of chips, for the reader: the facts of each issue the reader sees;
 * an ID that is missing from the answer, or `null`, is hidden or unknown and stays plain text.
 */
export type ChipReader = (ids: readonly string[]) => Promise<ChipAnswers>;

/** A chip on the page: the element its status is drawn into, and its ID. */
export interface ChipPlace {
  readonly slot: HTMLElement;
  readonly id: string;
  /** Tells the places apart for as long as they are shown. */
  readonly serial: number;
}

/**
 * The chips the editor shows now. Each chip's node view adds its place here, and the screen draws
 * the status of each into its place (a React portal), so the status is the app's own `StatusPill`.
 */
export class ChipViews {
  private places: readonly ChipPlace[] = [];
  private serials = 0;
  private readonly listeners = new Listeners();

  readonly subscribe = this.listeners.subscribe;

  readonly snapshot = (): readonly ChipPlace[] => this.places;

  readonly add = (place: Omit<ChipPlace, "serial">): void => {
    this.serials += 1;
    this.places = [...this.places, { ...place, serial: this.serials }];
    this.listeners.notify();
  };

  readonly remove = (slot: HTMLElement): void => {
    this.places = this.places.filter((place) => place.slot !== slot);
    this.listeners.notify();
  };
}

/** What the screen needs of the chips: to follow them. */
export type ChipWatch = Pick<ChipViews, "subscribe" | "snapshot">;

/** What a node view of a chip needs of the chips: to add its place and take it away. */
export type ChipPlaces = Pick<ChipViews, "add" | "remove">;

const chipSpec = specOf("issueChip");

/** The name of the chip node. */
export const chipName = chipSpec.name;

/** The attribute of a chip: its issue ID. */
export const ID: keyof Attrs = "id";

/** The chip node: one piece in the line, drawn by its node view. */
export function chipNode(views: ChipPlaces) {
  return Node.create({
    name: chipSpec.name,
    group: chipSpec.group,
    inline: chipSpec.inline,
    atom: chipSpec.atom,
    selectable: true,
    addAttributes() {
      return { [ID]: { default: "" } };
    },
    parseHTML() {
      return [];
    },
    renderHTML({ node }: { readonly node: PmNode }) {
      return ["span", partOf(part.issueId), String(node.attrs[ID] ?? "")];
    },
    addNodeView() {
      return ({ node }: { readonly node: PmNode }) => {
        const id = String(node.attrs[ID] ?? "");
        const dom = document.createElement("span");
        const idText = document.createElement("span");
        setPart(idText, partOf(part.issueId));
        idText.textContent = id;
        const slot = document.createElement("span");
        dom.append(idText, slot);
        views.add({ slot, id });
        return {
          dom,
          ignoreMutation: () => true,
          destroy: () => {
            views.remove(slot);
          },
        };
      };
    },
  });
}

/** Puts the attributes of a part on an element the editor made. */
function setPart(element: HTMLElement, attributes: PartAttributes): void {
  const named: readonly (readonly [string, string | undefined])[] = [
    ["data-part", attributes["data-part"]],
    ["data-variant", attributes["data-variant"]],
    ["data-state", attributes["data-state"]],
  ];
  for (const [name, value] of named) {
    if (value === undefined) {
      element.removeAttribute(name);
    } else {
      element.setAttribute(name, value);
    }
  }
}
