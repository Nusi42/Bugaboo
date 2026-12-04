import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";

import { doNothing } from "./do-nothing.ts";
import { SearchField } from "./SearchField.tsx";

/** Words of the tests, not text for people. */
const words = {
  label: "Find words",
  clear: "Clear the words",
  description: "Find words in titles and descriptions",
  none: "",
};

describe("qry_02 a search box with a short hint", () => {
  it("gives the whole sentence to screen readers as its description, not as its hint", () => {
    const markup = renderToStaticMarkup(
      <SearchField
        label={words.label}
        value={words.none}
        onChange={doNothing}
        clearLabel={words.clear}
        placeholder={words.label}
        description={words.description}
      />,
    );
    // The box points to an element hidden from the eye that holds the whole sentence.
    expect(markup).toMatch(
      new RegExp(
        `id="([^"]+)"[^>]*data-part="visually-hidden">${words.description}<.*aria-describedby="\\1[ "]`,
        "su",
      ),
    );
    expect(markup).toContain(`placeholder="${words.label}"`);
  });
});
