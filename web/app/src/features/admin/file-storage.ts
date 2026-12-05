import type { Schema } from "@bugaboo/api-client";
import type { MessageKey } from "@bugaboo/messages";

type Store = Schema<"FileStoreKind">;

/** The name of each file storage, as the page and the status page write it. */
export const fileStoreNames: Readonly<Record<Store, MessageKey>> = {
  "this-computer": "file-storage.this-computer",
  s3: "file-storage.s3",
};

/** The other file storage: where `bugaboo files move` would take the files. */
export const otherStore: Readonly<Record<Store, Store>> = {
  "this-computer": "s3",
  s3: "this-computer",
};
