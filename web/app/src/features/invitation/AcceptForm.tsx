import { t } from "@bugaboo/messages";
import { Alert, alertTone, Form, SubmitButton } from "@bugaboo/ui";
import { useState } from "react";

import { useAfterSignIn } from "../../shared/after-sign-in.ts";
import { api } from "../../shared/api.ts";
import { carryOverLook } from "../../shared/carry-look.ts";
import { isPasswordProblem, messageOf } from "../../shared/errors.ts";
import { NameField, NewPasswordField } from "../../shared/fields.tsx";

export interface AcceptFormProps {
  /** The secret from the invitation link. */
  readonly secret: string;
  /** The address the account will get. */
  readonly email: string;
}

/** The name and password of somebody who is invited: the e-mail address comes with the invitation. */
export function AcceptForm({ secret, email }: AcceptFormProps) {
  const afterSignIn = useAfterSignIn();
  const [name, setName] = useState("");
  const [password, setPassword] = useState("");
  const [again, setAgain] = useState("");
  const accept = api.query.useMutation("post", "/api/v1/auth/invitations/accept", {
    onSuccess: async (answer) => {
      // The secret is used up: it leaves the address and the history of the browser.
      window.history.replaceState(null, "", window.location.pathname + window.location.search);
      if (answer.person !== null && answer.person !== undefined) {
        await carryOverLook();
      }
      afterSignIn(answer);
    },
  });
  const tooWeak = isPasswordProblem(accept.error);
  return (
    <Form
      onSubmit={() => {
        accept.mutate({ body: { secret, name: name.trim(), password } });
      }}
    >
      <p>{t("invitation.intro", { email })}</p>
      <NameField value={name} onChange={setName} />
      <NewPasswordField
        value={password}
        onChange={(value) => {
          accept.reset();
          setPassword(value);
        }}
        problem={tooWeak ? messageOf(accept.error) : undefined}
        again={again}
        onAgainChange={setAgain}
      />
      {accept.isError && !tooWeak ? (
        <Alert tone={alertTone.danger}>{messageOf(accept.error)}</Alert>
      ) : null}
      <SubmitButton wide isPending={accept.isPending}>
        {t("invitation.submit")}
      </SubmitButton>
    </Form>
  );
}
