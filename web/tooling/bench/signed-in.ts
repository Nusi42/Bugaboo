import { type ApiSession } from "../../app/e2e/support/api.ts";

/** Whether the server refused the request because the session has ended. */
function notSignedIn(error: unknown): boolean {
  return error instanceof Error && error.message.includes("auth.not-signed-in");
}

/**
 * A person signed in for the whole run of the benchmarks. A session ends after the idle time of
 * the organization, and a full run waits longer than that between the scenarios of one person: a
 * read the server refuses for it signs the person in again and is asked once more, so the refused
 * read is never timed.
 */
export class SignedIn {
  private session: ApiSession | undefined;
  private readonly signIn: () => Promise<ApiSession>;

  constructor(signIn: () => Promise<ApiSession>) {
    this.signIn = signIn;
  }

  /** Reads with the session, signed in again once when the server says it has ended. */
  async use<T>(read: (session: ApiSession) => Promise<T>): Promise<T> {
    this.session ??= await this.signIn();
    try {
      return await read(this.session);
    } catch (error) {
      if (!notSignedIn(error)) {
        throw error;
      }
      this.session = await this.signIn();
      return read(this.session);
    }
  }
}
