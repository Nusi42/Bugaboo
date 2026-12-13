import { t } from "@bugaboo/messages";

import { messageOf } from "../../shared/errors.ts";
import { movedPins, useOrderPins, type Pin } from "./pins.ts";

/**
 * The one move of a pin to another place: the whole order goes to the server, and what the person is told (its new
 * place, or why it was refused) is told once the server has answered, through `tell`, to the one place the section says
 * it from. A drop and *Move up* and *Move down* are this same move.
 */
export function useMovePinTo(pins: readonly Pin[], tell: (words: string) => void) {
  const order = useOrderPins();
  return (pin: Pin, from: number, to: number): void => {
    order.mutate(
      { body: { pins: [...movedPins(pins, from, to)] } },
      {
        onSuccess: () => {
          tell(t("pins.moved", { name: pin.name, place: to + 1, total: pins.length }));
        },
        onError: (error: unknown) => {
          tell(messageOf(error));
        },
      },
    );
  };
}

/** The way to move a pin up or down (the menu of a pin): `by` places, from the one it stands on. */
export function useMovePin(
  pin: Pin,
  place: number,
  pins: readonly Pin[],
  tell: (words: string) => void,
) {
  const moveTo = useMovePinTo(pins, tell);
  return (by: number): void => {
    moveTo(pin, place, place + by);
  };
}
