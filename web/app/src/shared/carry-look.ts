import { parseAppearance, readStored, storageKey } from "@bugaboo/ui";

import { appearanceForShell, appearanceOf, changesForAppearance } from "./appearance-setting.ts";
import { changeMySettings } from "./change-my-settings.ts";
import type { SettingChange } from "./setting-change.ts";

/**
 * The settings that make a new account look the way this device was set before anybody signed in
 * (the theme bar of the first pages): what differs from the starting look, so a bar that was never
 * touched carries nothing, and *Match my device* stays what a new account has already (THM-02).
 */
export function lookToCarry(kept: string | null): readonly SettingChange[] {
  if (kept === null) {
    return [];
  }
  return changesForAppearance(appearanceForShell(appearanceOf()), parseAppearance(kept));
}

/**
 * Gives the account that was just made the look the device had before, so the first page after the
 * first sign-in is the one the person chose. Call it with the person signed in and before the
 * choices of the device are forgotten; a refusal is told the way every change of a setting tells it.
 */
export async function carryOverLook(): Promise<void> {
  await changeMySettings(lookToCarry(readStored(storageKey.appearance)));
}
