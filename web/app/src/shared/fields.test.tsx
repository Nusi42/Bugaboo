import { t } from "@bugaboo/messages";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";

import { CurrentPasswordField } from "./fields.tsx";

/** Words of the tests, not text for people. */
const words = { empty: "" };

function draw(failure?: unknown): string {
  return renderToStaticMarkup(
    <CurrentPasswordField
      value={words.empty}
      onChange={vi.fn<(value: string) => void>()}
      failure={failure}
    />,
  );
}

describe("auth_01 the one field for the password a person has now", () => {
  it("shows the failure line only when it is given one", () => {
    expect(draw()).not.toContain('role="alert"');
    expect(draw(null)).not.toContain('role="alert"');
    expect(draw(new Error("x"))).toContain('role="alert"');
  });

  it("asks for it under the label Your password", () => {
    expect(draw()).toContain(t("field.confirm-password"));
  });
});
