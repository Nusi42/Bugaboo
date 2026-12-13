import { pinKey, type Pin } from "./pins.ts";
import { useMovePinTo } from "./use-move-pin.ts";

/**
 * The drop of a dragged pin onto the place of another: the pin takes that place, as for *Move up* and *Move down*, which
 * are the same move without the pointer (`useMovePinTo`).
 */
export function useDropPin(pins: readonly Pin[], tell: (words: string) => void) {
  const moveTo = useMovePinTo(pins, tell);
  return (dragged: string, to: number): void => {
    const from = pins.findIndex((pin) => pinKey(pin) === dragged);
    const pin = pins[from];
    if (pin === undefined || from === to) {
      return;
    }
    moveTo(pin, from, to);
  };
}
