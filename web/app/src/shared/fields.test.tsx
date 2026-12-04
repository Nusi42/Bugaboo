import { t } from "@bugaboo/messages";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";

import { CurrentPasswordField, NewPasswordField } from "./fields.tsx";
import { passwordsDiffer } from "./passwords-differ.ts";

/** Words of the tests, not text for people. */
const words = { first: "a-long-first-password", other: "another-password-x", empty: "" };

function newPassword(again: string): string {
  return renderToStaticMarkup(
    <NewPasswordField
      value={words.first}
      onChange={vi.fn<(value: string) => void>()}
      again={again}
      onAgainChange={vi.fn<(value: string) => void>()}
    />,
  );
}

describe("auth_01 a new password is asked twice and the form waits until both match", () => {
  it("draws the second box under the first, both for a new password", () => {
    const markup = newPassword("");
    expect(markup.match(/autoComplete="new-password"/gu)).toHaveLength(2);
    expect(markup).toContain(t("field.password"));
    expect(markup).toContain(t("field.password-again"));
  });

  it("holds the form back only while the two differ", () => {
    expect(passwordsDiffer(words.first, words.other)).toBe(true);
    expect(passwordsDiffer(words.first, "")).toBe(true);
    expect(passwordsDiffer(words.first, words.first)).toBe(false);
    expect(passwordsDiffer("", "")).toBe(false);
  });

  it("says nothing about the two being the same before the second box was left", () => {
    expect(newPassword(words.other)).not.toContain(t("error.password.not-the-same"));
  });
});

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
