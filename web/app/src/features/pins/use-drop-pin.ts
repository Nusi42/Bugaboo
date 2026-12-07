import { t } from "@bugaboo/messages";
import { useState } from "react";

import { messageOf } from "../../shared/errors.ts";
import { movedPins, pinKey, useOrderPins, type Pin } from "./pins.ts";

/**
 * The drop of a dragged pin onto the place of another: the pin takes that place and the whole order goes to the server,
 * as for *Move up* and *Move down*, which are the same move without the pointer. What the person is told (its new place,
 * or why it was refused) is told once the server has answered.
 */
export function useDropPin(pins: readonly Pin[]) {
  const order = useOrderPins();
  const [said, setSaid] = useState<string | null>(null);
  const drop = (dragged: string, to: number): void => {
    const from = pins.findIndex((pin) => pinKey(pin) === dragged);
    const pin = pins[from];
    if (pin === undefined || from === to) {
      return;
    }
    order.mutate(
      { body: { pins: [...movedPins(pins, from, to)] } },
      {
        onSuccess: () => {
          setSaid(t("pins.moved", { name: pin.name, place: to + 1, total: pins.length }));
        },
        onError: (error: unknown) => {
          setSaid(messageOf(error));
        },
      },
    );
  };
  return { drop, said };
}
