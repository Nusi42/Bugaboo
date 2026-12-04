import { useEffect, useState } from "react";

import { issueTypeLinesOf, useIssueTypes } from "../issue-types/index.ts";
import { mayOpenProjectPage, projectPages } from "../../shared/project-pages.ts";
import { useProject } from "../projects/index.ts";
import type { FormDraft } from "./find-new-issue-draft.ts";
import {
  emptyForm,
  hasWriting,
  offersNoType,
  withType,
  type NewIssueValues,
} from "./new-issue-form.ts";
import { forgetStartTitle, lastProject, titleToStartWith } from "./new-issue-state.ts";
import { useNewIssueDraft } from "./use-new-issue-draft.ts";

/** What the fields of the form of a new issue are made of. */
export interface NewIssueValuesState {
  /** The project as the form was told: a short name. */
  readonly address: string | undefined;
  readonly pick: (address: string) => void;
  /** The project, once it is read: its name and short name. */
  readonly project: { readonly name: string; readonly shortName: string } | undefined;
  readonly types: readonly { readonly id: string; readonly name: string }[];
  /** The project offers no issue type, so no issue can be created in it. */
  readonly noType: boolean;
  /** The project, its types and its draft have been read (or there is no project to read yet). */
  readonly loaded: boolean;
  readonly values: NewIssueValues;
  /** The person may change the layout of the form of this project (*Customize this form*). */
  readonly canCustomize: boolean;
  readonly change: (values: NewIssueValues) => void;
  /** The draft found for this project, until it is used or thrown away. */
  readonly offered: FormDraft | null;
  readonly continueDraft: (draft: FormDraft) => void;
  readonly dropDraft: () => void;
  /** The issue was made: the draft goes, and the form starts again with the same project and type. */
  readonly startAgain: () => void;
  /** The issue was made and the dialog is done: the draft goes. */
  readonly forgetDraft: () => void;
}

/**
 * The types the project offers: a retired type, or one the project switched off, is not chosen
 * from. The server refuses them as well.
 */
function offeredOnly(
  lines: Readonly<ReturnType<typeof issueTypeLinesOf>>,
): ReturnType<typeof issueTypeLinesOf> {
  return lines.filter((type) => !type.retired && type.here?.offered !== false);
}

/**
 * What the form holds, starting empty or with the title Quick search hands over; that title is
 * forgotten once the form closes, so a form opened another way starts empty.
 */
function useStartValues() {
  const values = useState<NewIssueValues>(() => ({ ...emptyForm, title: titleToStartWith() }));
  useEffect(() => forgetStartTitle, []);
  return values;
}

/**
 * The values of the form of a new issue (ISS-11): the project it starts with, the type that is the
 * first until another is picked, and the draft that is kept while the person writes and offered
 * when the form opens.
 */
export function useNewIssueValues(): NewIssueValuesState {
  const [address, setAddress] = useState<string | undefined>(lastProject());
  const [typed, setTyped] = useStartValues();
  const [dropped, setDropped] = useState(false);
  const projectRead = useProject(address);
  const found = projectRead.data;
  // Until the project is known nothing is asked.
  const read = useIssueTypes(found?.project.short_name ?? "");
  const types = offeredOnly(issueTypeLinesOf(read.data?.pages));
  const draft = useNewIssueDraft(found?.project.id);
  const values = withType(typed, types);
  const change = (next: NewIssueValues): void => {
    setTyped(next);
    draft.keep(next);
  };
  return {
    address,
    types,
    noType: found !== undefined && offersNoType(read.isSuccess, types),
    loaded: found === undefined ? !projectRead.isLoading : !read.isLoading && !draft.looking,
    values,
    canCustomize: found !== undefined && mayOpenProjectPage(projectPages.layouts, found),
    change,
    project:
      found === undefined
        ? undefined
        : { name: found.project.name, shortName: found.project.short_name },
    offered: draft.found !== null && !dropped && !hasWriting(typed) ? draft.found : null,
    pick: (picked) => {
      setAddress(picked);
      setDropped(false);
    },
    continueDraft: (kept) => {
      change(kept.values);
      setDropped(true);
    },
    dropDraft: () => {
      draft.forget();
      setDropped(true);
    },
    startAgain: () => {
      draft.forget();
      setTyped({ ...emptyForm, issueType: values.issueType });
    },
    forgetDraft: draft.forget,
  };
}
