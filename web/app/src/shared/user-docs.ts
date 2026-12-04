/** Where the user docs are published: the folder `userDocs/` of the public repository. */
const USER_DOCS = "https://github.com/Nusi42/Bugaboo/blob/main/userDocs/";

/** The address of a page of the user docs, by its path under `userDocs/` (with an anchor if it has one). */
export function userDocsAddress(page: string): string {
  return `${USER_DOCS}${page}`;
}

/** The page of the user docs on connecting AI apps (AI-20, AI-22). */
export const AI_APPS_DOCS = userDocsAddress("ai/ai-apps.md");
