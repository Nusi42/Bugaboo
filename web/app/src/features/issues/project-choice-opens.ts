/** Where the projects to choose from stand: in the page, or over it from a button. */
export const projectChoiceOpens = { inPlace: "in-place", over: "over" } as const;
export type ProjectChoiceOpens = (typeof projectChoiceOpens)[keyof typeof projectChoiceOpens];
