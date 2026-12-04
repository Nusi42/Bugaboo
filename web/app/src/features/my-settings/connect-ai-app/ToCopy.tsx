import { t } from "@bugaboo/messages";
import { CopyButton, partOf, part } from "@bugaboo/ui";

/** A text to type or paste, with its button that copies it. */
export function ToCopy({ text, label }: { readonly text: string; readonly label: string }) {
  return (
    <div {...partOf(part.stack)}>
      <code {...partOf(part.keyBox, { variants: ["small"] })}>{text}</code>
      <div {...partOf(part.row)}>
        <CopyButton text={text} label={label} copiedLabel={t("connect-ai-app.copied")} />
      </div>
    </div>
  );
}
