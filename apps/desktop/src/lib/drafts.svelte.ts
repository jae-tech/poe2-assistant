import type { Profile } from './bindings/Profile.ts';
import { cleaned, sameProfile } from './profile.ts';

/** What is typed into the character form but not saved. It lives outside the
 *  page, so that visiting another page does not lose it. */
class Drafts {
  /** By profile id; 0 is a character that is not registered yet. */
  #forms = $state<Record<number, Profile>>({});
  adding = $state(false);

  /** The form for this profile, started from its saved state. */
  start(saved: Profile) {
    this.#forms[saved.id] ??= structuredClone(saved);
  }
  /** Takes over what the game's log knows, whatever else is typed in. */
  follow(saved: Profile) {
    const form = this.#forms[saved.id];
    if (!form) return;
    form.name = saved.name;
    form.className = saved.className;
    form.stats.level = saved.stats.level;
  }
  get(id: number): Profile | undefined {
    return this.#forms[id];
  }
  changed(saved: Profile): boolean {
    const form = this.#forms[saved.id];
    return form !== undefined && !sameProfile(form, saved);
  }
  value(id: number): Profile {
    return cleaned($state.snapshot(this.#forms[id]) as Profile);
  }
  reset(saved: Profile) {
    this.#forms[saved.id] = structuredClone(saved);
  }
  /** Forgets characters that were deleted. */
  keep(ids: number[]) {
    for (const id of Object.keys(this.#forms).map(Number)) {
      if (id !== 0 && !ids.includes(id)) delete this.#forms[id];
    }
  }
}

export const drafts = new Drafts();
