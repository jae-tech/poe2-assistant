type Ask = (raw: string) => Promise<string | null>;

/** Asks once per item text. What was not there is asked for again next time. */
export function remembering(ask: Ask): Ask {
  const asked = new Map<string, Promise<string | null>>();
  return (raw) => {
    const known = asked.get(raw);
    if (known) return known;
    const picture = ask(raw)
      .catch(() => null)
      .then((found) => {
        if (!found) asked.delete(raw);
        return found;
      });
    asked.set(raw, picture);
    return picture;
  };
}
