import { api } from './api.ts';
import type { UpdateView } from './bindings/UpdateView.ts';
import { version } from './changelog.ts';

const SEEN = 'seenVersion';

/** The state of the update, shared by the menu and the update page. */
class Updates {
  view = $state<UpdateView | null>(null);
  installing = $state(false);
  error = $state('');
  #seen = $state(localStorage.getItem(SEEN));

  /** Something on the update page was not looked at yet. */
  readonly news = $derived(this.view?.status === 'ready' || this.#seen !== version);

  load = async () => {
    this.view = await api.updateView();
  };
  /** Ends the app. Comes back only when that failed. */
  install = async () => {
    this.installing = true;
    this.error = '';
    try {
      await api.installUpdate();
    } catch (e) {
      this.error = String(e);
    }
    this.installing = false;
  };
  markSeen() {
    this.#seen = version;
    localStorage.setItem(SEEN, version);
  }
}

export const updates = new Updates();
