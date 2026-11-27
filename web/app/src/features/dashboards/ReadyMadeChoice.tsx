import type { Schema } from "@bugaboo/api-client";
import { t } from "@bugaboo/messages";
import { Button, buttonLook, part, partOf } from "@bugaboo/ui";
import { useState } from "react";

import { BoxContent } from "./BoxContent.tsx";
import { BoxQuestions } from "./BoxQuestions.tsx";
import { bodyOf, kindName, useBoxPreview, type AskedBox, type Box } from "./dashboards.ts";
import type { GridPlace } from "./grid-layout.ts";
import { atEnd, isAnswered, useReadyMadeBoxes, type BoxAnswers } from "./ready-made.ts";

/**
 * The box a ready-made choice adds: as the list gives it, or, once everything it asks is answered,
 * as the server writes the answers into its search. `ready` while the box is the one to add: not
 * before the server wrote the answers of now in.
 */
function useAnsweredBox(
  item: Schema<"ReadyMadeItem">,
  answers: BoxAnswers | null,
): { readonly box: Box; readonly ready: boolean } {
  const asks = item.asks ?? null;
  const answered = asks !== null && answers !== null && isAnswered(asks, answers);
  const read = useReadyMadeBoxes(answers ?? {}, answered);
  const found = read.data?.boxes.find((each) => each.which === item.which);
  if (!answered || found === undefined) {
    return { box: item.box, ready: asks === null };
  }
  return { box: found.box, ready: !read.isPlaceholderData };
}

/**
 * One ready-made box: its name, its kind, a live preview of it for the person, and *Add*. A box that
 * asks something (a project, a release) asks it first, and adds only once it is answered.
 */
export function ReadyMadeChoice({
  item,
  places,
  isOpen,
  onAdd,
}: {
  readonly item: Schema<"ReadyMadeItem">;
  readonly places: readonly GridPlace[];
  readonly isOpen: boolean;
  readonly onAdd: (box: AskedBox) => void;
}) {
  // `null` while nothing is asked yet; the questions show once *Add* is pressed.
  const [answers, setAnswers] = useState<BoxAnswers | null>(null);
  const { box, ready } = useAnsweredBox(item, answers);
  const asked = atEnd(bodyOf(box), places);
  const preview = useBoxPreview(asked, isOpen);
  const asks = item.asks ?? null;
  return (
    <li {...partOf(part.addBoxChoice)}>
      <h3 {...partOf(part.formSectionTitle)}>{item.box.title}</h3>
      <p {...partOf(part.addBoxCaption)}>{t(kindName[item.box.kind])}</p>
      <div {...partOf(part.addBoxPreview)} inert>
        <BoxContent box={box} read={preview} />
      </div>
      {asks !== null && answers !== null ? (
        <BoxQuestions asks={asks} answers={answers} onChange={setAnswers} />
      ) : null}
      <Button
        look={buttonLook.quiet}
        isDisabled={answers !== null && !ready}
        onPress={() => {
          if (ready) {
            onAdd(asked);
          } else {
            setAnswers({});
          }
        }}
      >
        {t("dashboards.add-this", { title: item.box.title })}
      </Button>
    </li>
  );
}
