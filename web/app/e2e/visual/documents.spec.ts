import { putOnTheme, themes } from "../support/checks.ts";
import { expect, test } from "../support/fixtures.ts";
import { drawn } from "../support/frames.ts";
import { onlyOnWindows, visual } from "./clock.ts";
import { atFixedTimes, createDocumentsOfPictures } from "./documents-scene.ts";
import { scenes } from "./documents-screens.ts";
import { open } from "./openings.ts";
import { sizeOf } from "./scene.ts";

// The reference pictures of the document screens (architecture §11, *Visual tests*, DOC-01, DOC-02, DOC-05, DOC-07,
// DOC-08): the tree, a page, a file with its versions, the editor, the comparison of two versions, the trash and *Search
// documents*, in the four themes, on a computer and on a phone, on the same fixed sample and clock as the views. What
// the server stamps with the real moment (when a version was saved, a document changed or deleted) is given one fixed
// moment (`atFixedTimes`), so the pictures do not change with the day they are taken.

test.skip(process.platform !== "win32", onlyOnWindows);
test.use({ sample: "fixed", preparation: { run: createDocumentsOfPictures } });

// A scene that the settings do not list would never be pictured, and a name of the settings without a scene never taken:
// either stops the suite with what to change.
for (const kind of Object.keys(scenes)) {
  if (!visual.documents.includes(kind)) {
    throw new RangeError(
      `The scene ${kind} of documents-screens.ts is not in the documents of the settings.`,
    );
  }
}

for (const device of visual.devices) {
  const size = sizeOf(device);
  test.describe(device, () => {
    test.use({ viewport: size, hasTouch: device === "phone" });
    for (const kind of visual.documents) {
      const scene = scenes[kind];
      if (scene === undefined) {
        throw new RangeError(
          `The picture ${kind} of the settings has no scene in documents-screens.ts.`,
        );
      }
      for (const theme of themes) {
        test(`visual documents ${kind} ${theme.id} ${device}`, async ({ page }) => {
          await atFixedTimes(page);
          await open(page, scene.opening);
          await scene.act?.(page);
          await putOnTheme(page, theme);
          // The pointer rests at the edge: nothing is hovered (the button that was pressed, a row of the tree).
          await page.mouse.move(size.width - 2, size.height / 2);
          await drawn(page);
          await expect(page).toHaveScreenshot(`${kind}-${theme.id}-${device}.png`);
        });
      }
    }
  });
}
