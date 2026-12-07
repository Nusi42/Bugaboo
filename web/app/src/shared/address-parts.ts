/**
 * The changing parts of an address that has the form of the address of a route, by their names, or none when the
 * address is of another form: `/p/WEB/issues` against `/p/$project/issues` gives `{ project: "WEB" }`. The one matcher
 * of addresses: a slash at the end of the address does not count, and a changing part is never empty.
 */
export function partsOfAddress(
  path: string,
  address: string,
): Readonly<Record<string, string>> | undefined {
  const whole = address.length > 1 && address.endsWith("/") ? address.slice(0, -1) : address;
  const want = path.split("/");
  const have = whole.split("/");
  if (want.length !== have.length) {
    return undefined;
  }
  const parts: Record<string, string> = {};
  for (const [at, word] of want.entries()) {
    const given = have[at] ?? "";
    if (word.startsWith("$")) {
      if (given === "") {
        return undefined;
      }
      parts[word.slice(1)] = decodeURIComponent(given);
    } else if (word !== given) {
      return undefined;
    }
  }
  return parts;
}
