/**
 * A row of quick search that is a way on rather than something found (UX §6.2): `on` ends its group
 * whenever words are typed (*Search all issues for …*), `instead` is offered only when nothing at
 * all was found (*Create issue …*). It stands here, not in the shell, so a feature names it without
 * loading the shell.
 */
export const wayOf = { on: "on", instead: "instead" } as const;
export type QuickWay = (typeof wayOf)[keyof typeof wayOf];
