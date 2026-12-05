/**
 * The page editor alone, for its browser tests (DOC-01, DOC-04): the editor of `@bugaboo/editor` as
 * the screen of a page will hold it, served on the origin of a real server and under its content
 * security policy, with the answers about chips given by the test. The page reads what to start with
 * from its address: `text` (the Markdown), `look` (the theme) and `chips` (the answers, as JSON).
 * It writes the Markdown the editor gave last into a hidden `output`, and the answers about chips
 * come when the test sends the event `bench-answer`.
 */
import "@bugaboo/ui/theme.css";
import type { ChipFacts } from "@bugaboo/editor";
import { createRoot } from "react-dom/client";

import { ANSWER_EVENT, TEXT_OUTPUT } from "./bench.ts";
import { benchLabels } from "./labels.ts";

const address = new URLSearchParams(location.search);
document.documentElement.dataset["look"] = address.get("look") ?? "daylight";

/** Whether a value of the address is the facts of a chip. */
function isFacts(value: unknown): value is ChipFacts {
  return (
    typeof value === "object" &&
    value !== null &&
    "status" in value &&
    "title" in value &&
    "group" in value
  );
}

const given: unknown = JSON.parse(address.get("chips") ?? "{}");
const answers = new Map(
  Object.entries(typeof given === "object" && given !== null ? given : {}).filter(
    (entry: readonly [string, unknown]): entry is [string, ChipFacts] => isFacts(entry[1]),
  ),
);
const answered = new Promise<void>((resolve) => {
  document.addEventListener(ANSWER_EVENT, () => {
    resolve();
  });
});

const output = document.createElement("output");
output.id = TEXT_OUTPUT;
output.hidden = true;
const text = address.get("text") ?? "";
output.textContent = text;
document.body.append(output);

// As on the screen of a page, the editor comes in a chunk of its own, the first time it is opened.
const { PageEditor } = await import("@bugaboo/editor");
const root = document.querySelector("#root");
if (root !== null) {
  createRoot(root).render(
    <PageEditor
      text={text}
      imageHosts={["images.example.com"]}
      labels={benchLabels}
      onText={(changed) => {
        output.textContent = changed;
      }}
      chips={async (ids) => {
        await answered;
        return Object.fromEntries(ids.map((id) => [id, answers.get(id) ?? null]));
      }}
    />,
  );
}
