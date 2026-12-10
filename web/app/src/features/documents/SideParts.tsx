import { Button, buttonLook, partOf, part } from "@bugaboo/ui";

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
            variants: [heading.level > 2 && "deep"],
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
