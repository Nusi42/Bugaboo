import { t } from "@bugaboo/messages";
import { Button, buttonLook, Form, part, partOf, SubmitButton, Window } from "@bugaboo/ui";
import { useId, type ReactNode } from "react";

import { MistakeNote } from "./MistakeNote.tsx";
import type { Mistakes } from "./mistakes.ts";
import { useWindowProps } from "./use-window-props.ts";
import type { WindowForm } from "./window-forms.ts";

export interface FormWindowProps {
  readonly form: WindowForm;
  readonly title: string;
  /** The name of the button that does what the window is for. */
  readonly submit: string;
  readonly onSubmit: () => void;
  readonly onClose: () => void;
  /** A box holds no value yet: the button that saves is off and the window says why. */
  readonly mistakes?: Mistakes;
  /**
   * There is nothing to save (a thing is already where the window would put it): the ID of the note in the body that
   * says why. While it is given, the button that saves is off and points at that note.
   */
  readonly nothingToDo?: string | undefined;
  /** The save is on its way: the button waits and cannot be pressed again. */
  readonly pending?: boolean;
  /** More buttons of the footer, before *Cancel*: a way out that is not a save (*Delete*). */
  readonly extra?: ReactNode;
  readonly children: ReactNode;
}

/** No box holds text that is no value. */
const noMistakes: Mistakes = [];

/**
 * The button that saves: off while a note says why (`why`, the IDs of the notes), and a screen reader reads those notes
 * with it.
 */
function SaveButton({
  form,
  why,
  pending,
  children,
}: {
  readonly form: string;
  readonly why: string | undefined;
  readonly pending: boolean;
  readonly children: string;
}) {
  return (
    <SubmitButton
      form={form}
      isDisabled={why !== undefined}
      isPending={pending}
      {...(why === undefined ? {} : { describedBy: why })}
    >
      {children}
    </SubmitButton>
  );
}

/** The buttons of the footer: `extra` first, then *Cancel*, then the button that saves. */
function FooterActions({
  extra,
  onClose,
  children,
}: {
  readonly extra: ReactNode;
  readonly onClose: () => void;
  readonly children: ReactNode;
}) {
  return (
    <div {...partOf(part.windowFooterActions)}>
      {extra}
      <Button look={buttonLook.quiet} onPress={onClose}>
        {t("common.cancel")}
      </Button>
      {children}
    </div>
  );
}

/**
 * A window with one form (UX §6.3): its form, *Cancel* and the button that saves, at the right; `extra`
 * stands before them, at the start of the footer. The window of *Set dates…*, of *Change due date …* and
 * of a release.
 */
export function FormWindow({
  form,
  title,
  submit,
  onSubmit,
  onClose,
  mistakes = noMistakes,
  nothingToDo,
  pending = false,
  extra,
  children,
}: FormWindowProps) {
  const formId = useId();
  const mistakesId = useId();
  const why = notesOf(nothingToDo, mistakes.length > 0 ? mistakesId : undefined);
  return (
    <Window
      {...useWindowProps(form)}
      title={title}
      isOpen
      onOpenChange={(isOpen) => {
        if (!isOpen) {
          onClose();
        }
      }}
      footer={
        <FooterActions extra={extra} onClose={onClose}>
          <SaveButton form={formId} why={why} pending={pending}>
            {submit}
          </SaveButton>
        </FooterActions>
      }
    >
      <Form
        id={formId}
        onSubmit={() => {
          if (why === undefined) {
            onSubmit();
          }
        }}
      >
        {children}
        <MistakeNote mistakes={mistakes} id={mistakesId} />
      </Form>
    </Window>
  );
}

/** The IDs of the notes that say why the button that saves is off, or `undefined` while it is on. */
function notesOf(...ids: readonly (string | undefined)[]): string | undefined {
  const given = ids.filter((id) => id !== undefined);
  return given.length === 0 ? undefined : given.join(" ");
}
