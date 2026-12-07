import { dataOf } from "@bugaboo/api-client";

import { api } from "../../shared/api.ts";
import type { Sized, Transport } from "./transfer.ts";

/** The type of the bytes of a part, as the route of a part says it. */
const bytesType = "application/octet-stream";

/**
 * The calls every upload has whatever it is for, through the one connection of the app (ARCH-WEB-API): where the
 * server stands, a part, and throwing the upload away. Only the start and the finish differ between what a file is for.
 */
export const uploadParts: Pick<Transport<Sized, unknown>, "state" | "send" | "cancel"> = {
  state: async (upload) =>
    dataOf(
      await api.client.GET("/api/v1/uploads/{upload}", {
        params: { path: { upload } },
      }),
    ),
  send: async (upload, offset, bytes) =>
    dataOf(
      await api.client.PUT("/api/v1/uploads/{upload}", {
        params: { path: { upload }, query: { offset } },
        // The route takes the bytes as they are: the serializer hands over the part itself.
        body: "",
        bodySerializer: () => bytes,
        headers: { "content-type": bytesType },
      }),
    ),
  cancel: async (upload) => {
    await api.client.DELETE("/api/v1/uploads/{upload}", {
      params: { path: { upload } },
    });
  },
};

/** The four calls of an upload of an attachment of an issue or a comment. */
export const connection: Transport = {
  ...uploadParts,
  start: async ({ issue, comment, name, size }) =>
    dataOf(
      await api.client.POST("/api/v1/issues/{issue}/uploads", {
        params: { path: { issue } },
        body: { name, size, comment },
      }),
    ),
  finish: async (upload) =>
    dataOf(
      await api.client.POST("/api/v1/uploads/{upload}/finish", {
        params: { path: { upload } },
      }),
    ),
};
