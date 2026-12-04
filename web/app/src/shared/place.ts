import type { MessageKey } from "@bugaboo/messages";
import type { IconName } from "@bugaboo/ui/icons";

import type { Path } from "./paths.ts";
import type { PermissionKey } from "./permissions.ts";

/** The area of the app a screen belongs to; each has its own color in a light theme (UX §6). */
export type Area = "issues" | "time" | "agents" | "settings";

/**
 * How wide a page is on a computer (UX §3.1): a work page (a list, a board, a timeline, a dashboard) and a settings page
 * are wider than a reading page, which every other page is.
 */
export type PageKind = "work" | "settings";

/**
 * One screen of the signed-in app, as the menus, the top bar and quick search know it. The list
 * below is the one place that says which screens exist, where they sit and what they are called
 * (SSOT): a screen that is not in it has no menu entry, and one that is has it everywhere.
 */
export interface Place {
  readonly path: Path;
  readonly name: MessageKey;
  readonly icon: IconName;
  /** The screen this one belongs under: *Back* on a phone goes there. `null` for the start page. */
  readonly parent: Path | null;
  /** Only people who hold one of these permissions for the whole organization see it. */
  readonly anyOf?: readonly PermissionKey[];
  /** For a topic of a settings frame: the heading it is listed under in the left menu. */
  readonly group?: MessageKey;
  /** The area this screen starts; the screens under it (by `parent`) share it. Without one, a screen is in its parent's. */
  readonly area?: Area;
  /** How wide the page is on a computer; the screens under it (by `parent`) share it, except under a start of the app. */
  readonly page?: PageKind;
  /** More words quick search finds the screen by, besides its name (*MCP* and *Claude* for *Connect an AI app*). */
  readonly words?: MessageKey;
  /** Whether menus and quick search list it. A screen reached only from another one is not. */
  readonly listed: boolean;
}
