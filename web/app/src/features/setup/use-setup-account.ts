import type { SignedIn } from "../../shared/after-sign-in.ts";
import { api } from "../../shared/api.ts";
import { codeOf, messageOf } from "../../shared/errors.ts";
import { queryClient } from "../../shared/query-client.ts";
import { forgetPerson, statusOptions } from "../../shared/session.ts";

/** The request that makes the first administrator: the app learns that setup is over. */
export function useSetupAccount(onCreated: () => void, onWrongCode: (message: string) => void) {
  return api.query.useMutation("post", "/api/v1/auth/setup", {
    onSuccess: (answer: SignedIn) => {
      if (answer.person !== null && answer.person !== undefined) {
        forgetPerson();
      }
      void queryClient.invalidateQueries({ queryKey: statusOptions().queryKey });
      onCreated();
    },
    onError: (error: unknown) => {
      if (codeOf(error) === "auth.wrong-setup-code") {
        onWrongCode(messageOf(error));
      }
    },
  });
}
