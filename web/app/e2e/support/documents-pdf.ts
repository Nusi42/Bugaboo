import { dataOf } from "@bugaboo/api-client";

import { type ApiSession } from "./accounts.ts";
import { DOCUMENTS_PROJECT } from "./documents.ts";

/** A PDF of one page that writes each of `lines` on a line of its own in Helvetica, as a person saves one from a text. */
export function textPdf(lines: readonly string[]): string {
  const body = lines.map((line) => `(${line}) Tj T*\n`).join("");
  const content = `BT /F1 12 Tf 14 TL 20 280 Td\n${body}ET`;
  const pdf =
    "%PDF-1.4\n" +
    "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n" +
    "2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n" +
    "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Contents 4 0 R " +
    "/Resources << /Font << /F1 5 0 R >> >> >>\nendobj\n" +
    `4 0 obj\n<< /Length ${String(content.length)} >>\nstream\n${content}\nendstream\nendobj\n` +
    "5 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>\nendobj\n" +
    "trailer\n<< /Root 1 0 R /Size 6 >>\n%%EOF\n";
  return pdf;
}

/** Uploads a file to the top of the documents of WEB through the API, as the page does, in one part; its address. */
export async function uploadDocumentFile(
  session: ApiSession,
  name: string,
  content: string,
): Promise<string> {
  const bytes = new TextEncoder().encode(content);
  const started = dataOf(
    await session.client.POST("/api/v1/projects/{project}/documents/uploads", {
      params: { path: { project: DOCUMENTS_PROJECT } },
      body: { name, size: bytes.length },
    }),
  );
  dataOf(
    await session.client.PUT("/api/v1/uploads/{upload}", {
      params: { path: { upload: started.id }, query: { offset: 0 } },
      body: "",
      bodySerializer: () => bytes,
      headers: { "content-type": "application/octet-stream" },
    }),
  );
  return dataOf(
    await session.client.POST("/api/v1/document-uploads/{upload}/finish", {
      params: { path: { upload: started.id } },
      body: {},
    }),
  ).id;
}
