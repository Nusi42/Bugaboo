import type { PageEditorLabels } from "@bugaboo/editor";
import { t } from "@bugaboo/messages";

/** The words of the page editor in the person's language (UX §4.8): its toolbar, its boxes and its notes. */
export function pageEditorLabels(name: string): PageEditorLabels {
  return {
    text: t("documents.page-text", { name }),
    toolbar: t("documents.toolbar"),
    heading: t("documents.heading-tool"),
    bold: t("documents.bold-tool"),
    list: t("documents.list-tool"),
    checklist: t("documents.checklist-tool"),
    table: t("documents.table-tool"),
    image: t("documents.image-tool"),
    code: t("documents.code-tool"),
    itemDone: t("documents.item-done"),
    itemNotDone: t("documents.item-not-done"),
    imageTitle: t("documents.image-title"),
    imageAddress: t("documents.image-address"),
    imageDescription: t("documents.image-description"),
    imageAdd: t("documents.image-add"),
    imageRefused: t("documents.image-refused"),
    cancel: t("common.cancel"),
    unheld: {
      raw_html: t("documents.unheld.raw-html"),
      footnote: t("documents.unheld.footnote"),
      heading_level: t("documents.unheld.heading-level"),
      other: t("documents.unheld.other"),
    },
  };
}
