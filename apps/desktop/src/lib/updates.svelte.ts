import { api } from './api.ts';
import type { UpdateView } from './bindings/UpdateView.ts';
import { version } from './changelog.ts';

const SEEN = 'seenVersion';

/** The state of the update, shared by the menu and the update page. */
class Updates {
  view = $state<UpdateView | null>(null);
  #seen = $state(localStorage.getItem(SEEN));

  /** Something on the update page was not looked at yet. */
  readonly news = $derived(this.view?.status === 'ready' || this.#seen !== version);

  load = async () => {
    this.view = await api.updateView();
  };
  markSeen() {
    this.#seen = version;
    localStorage.setItem(SEEN, version);
  }
}

export const updates = new Updates();
