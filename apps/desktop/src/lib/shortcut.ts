/** Turns a key press into the text the app registers, or null while only
 *  Alt, Ctrl or Shift is held. */
export function shortcutText(e: Pick<KeyboardEvent, 'code' | 'altKey' | 'ctrlKey' | 'shiftKey'>): string | null {
  const key = /^(?:Key([A-Z])|Digit(\d)|(F\d{1,2}))$/.exec(e.code);
  if (!key) return null;
  const mods = [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift'].filter(Boolean);
  return [...mods, key[1] ?? key[2] ?? key[3]].join('+');
}
