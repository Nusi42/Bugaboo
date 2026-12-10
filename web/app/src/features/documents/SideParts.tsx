import { t } from "@bugaboo/messages";
import { Button, buttonLook, partOf, part, ShowMoreOf } from "@bugaboo/ui";

import { formatDateTime } from "../../shared/format.ts";
import { itemsOf } from "../../shared/paged.ts";
import { personName } from "../../shared/person.ts";
import { useVersions } from "./documents.ts";
import { useHeadings } from "./headings.ts";
import type { SidePartProps } from "./side-registry.ts";

/** *On this page*: the headings of the page, each of which brings its place into view. */
export function ContentsPart({ item }: SidePartProps) {
  const headings = useHeadings(item.id);
  if (headings.length === 0) {
    return null;
  }
  return (
    <ul {...partOf(part.list, { variants: ["tight"] })}>
      {headings.map((heading) => (
        <li
          key={heading.place}
          {...partOf(part.documentContentsItem, {
            variants: [heading.level === 2 && "sub", heading.level > 2 && "deep"],
          })}
        >
          <Button
            look={buttonLook.quiet}
            onPress={() => {
              heading.element.scrollIntoView({ block: "start" });
            }}
          >
            {heading.text}
          </Button>
        </li>
      ))}
    </ul>
  );
}

/** *Versions*: the versions of the document, newest first, each with its number, who saved it, when and its note. */
export function VersionsPart({ item }: SidePartProps) {
  const list = useVersions(item);
  const versions = itemsOf(list.data?.pages);
  return (
    <>
      <ul {...partOf(part.list, { variants: ["tight"] })}>
        {versions.map((version) => {
          const who =
            version.author === undefined || version.author === null
              ? ""
              : personName(version.author);
          const number = String(version.number ?? "");
          return (
            <li key={version.id} {...partOf(part.documentVersion)}>
              <span>
                {version.note === undefined || version.note === null
                  ? t("documents.version-row", { number, who })
                  : t("documents.version-row-note", { number, who, note: version.note })}
              </span>
              {version.saved_at === undefined || version.saved_at === null ? null : (
                <span {...partOf(part.muted)}>{formatDateTime(version.saved_at)}</span>
              )}
            </li>
          );
        })}
      </ul>
      <ShowMoreOf label={t("documents.more-versions")} list={list} />
    </>
  );
}
