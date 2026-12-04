/** Whether the second box of a new password says something other than the first. */
export function passwordsDiffer(password: string, again: string): boolean {
  return password !== again;
}
