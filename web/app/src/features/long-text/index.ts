// The texts of this area come along with its chunk (UX-07).
import "@bugaboo/messages/parts/long-text";

/**
 * What a screen shows around a long text being edited (ISS-17, ADR-0019): the notes, *Compare and save* and its
 * state, the same for the description of an issue, a long own field, a page and a ready-made page. The controller is
 * `shared/editing`; its words load with the screens that show them, not with the first page.
 */
export { ChangedAfterNote, LongTextNotices } from "./LongTextNotices.tsx";
export { useComparing } from "./use-comparing.tsx";
