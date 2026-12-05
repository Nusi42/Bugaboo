import type { PageEditorLabels } from "@bugaboo/editor";

/**
 * The words of the editor in the tests of the editor alone. The screen of a page gives the words of
 * the message catalog; the tests find the buttons and boxes by these.
 */
export const benchLabels: PageEditorLabels = {
  text: "Text of the page",
  toolbar: "Formatting",
  heading: "Heading",
  bold: "Bold",
  list: "List",
  checklist: "Checklist",
  table: "Table",
  image: "Image",
  code: "Code",
  itemDone: "Done",
  itemNotDone: "Not done",
  imageTitle: "Add an image",
  imageAddress: "Address",
  imageDescription: "Description",
  imageAdd: "Add the image",
  imageRefused: "This address is not shown on a page.",
  cancel: "Cancel",
  unheld: {
    raw_html: "This page has HTML in its text, which the editor cannot show. Edit its text here.",
    footnote: "This page has a footnote, which the editor cannot show. Edit its text here.",
    heading_level: "This page has a heading the editor does not offer. Edit its text here.",
    other: "This page has a part the editor cannot show. Edit its text here.",
  },
};
