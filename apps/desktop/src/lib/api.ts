import { invoke as call } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { AccountView } from './bindings/AccountView';
import type { Analysis } from './bindings/Analysis';
import type { BestModsView } from './bindings/BestModsView';
import type { BuildCheck } from './bindings/BuildCheck';
import type { BuildTypeInfo } from './bindings/BuildTypeInfo';
import type { BuildView } from './bindings/BuildView';
import type { CampaignView } from './bindings/CampaignView';
import type { CharacterView } from './bindings/CharacterView';
import type { EquipSlot } from './bindings/EquipSlot';
import type { GameView } from './bindings/GameView';
import type { ListedItem } from './bindings/ListedItem';
import type { NewPrice } from './bindings/NewPrice';
import type { OverlayLayout } from './bindings/OverlayLayout';
import type { OverlayState } from './bindings/OverlayState';
import type { OverlayWindow } from './bindings/OverlayWindow';
import type { PageStep } from './bindings/PageStep';
import type { PassivesView } from './bindings/PassivesView';
import type { PriceObservation } from './bindings/PriceObservation';
import type { Profile } from './bindings/Profile';
import type { Settings } from './bindings/Settings';
import type { Report } from './bindings/Report';
import type { Room } from './bindings/Room';
import type { Confirmed } from './bindings/Confirmed';
import type { EndgameView } from './bindings/EndgameView';
import type { Progress } from './bindings/Progress';
import type { Roadmap } from './bindings/Roadmap';
import type { FilterView } from './bindings/FilterView';
import type { GlossaryView } from './bindings/GlossaryView';
import type { SettingsView } from './bindings/SettingsView';
import type { Run } from './bindings/Run';
import type { TrialView } from './bindings/TrialView';
import type { Altar } from './bindings/Altar';
import type { RelicsView } from './bindings/RelicsView';
import type { SekhemaRun } from './bindings/SekhemaRun';
import type { SekhemaView } from './bindings/SekhemaView';
import type { StashSearch } from './bindings/StashSearch';
import type { StashView } from './bindings/StashView';
import type { UpdateView } from './bindings/UpdateView';

/** Keeps what went wrong for the report the player can copy. */
export const noteProblem = (text: string) => void call('note_problem', { text }).catch(() => undefined);

/** Many screens only stay empty when a command fails, so every failure is noted. */
async function invoke<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await call<T>(command, args);
  } catch (e) {
    noteProblem(`${command}: ${e}`);
    throw e;
  }
}

export const api = {
  analyzeText: (raw: string) => invoke<Analysis>('analyze_text', { raw }),
  overlayState: () => invoke<OverlayState>('overlay_state'),
  hideOverlay: () => invoke<void>('hide_overlay'),
  showHint: (height: number) => invoke<boolean>('show_hint', { height }),
  overlayWindow: () => invoke<OverlayWindow>('overlay_window'),
  saveOverlayLayout: (layout: OverlayLayout) => invoke<void>('save_overlay_layout', { layout }),
  startClickThrough: () => invoke<void>('start_click_through'),
  resetOverlay: () => invoke<void>('reset_overlay'),
  searchPrice: (raw: string) => invoke<void>('search_price', { raw }),
  openTrade: (raw: string, loose = false) => invoke<void>('open_trade', { raw, loose }),
  openTradePage: (raw: string | null, loose = false) => invoke<void>('open_trade_page', { raw, loose }),
  placeTradePage: (room: Room | null) => invoke<void>('place_trade_page', { room }),
  stepTradePage: (step: PageStep) => invoke<void>('step_trade_page', { step }),
  tradePageHost: () => invoke<string | null>('trade_page_host'),
  recentItems: () => invoke<ListedItem[]>('recent_items'),
  stashSearches: () => invoke<StashSearch[]>('stash_searches'),
  copySearch: (text: string) => invoke<void>('copy_search', { text }),
  stashView: () => invoke<StashView>('stash_view'),
  readStash: (account: string) => invoke<void>('read_stash', { account }),
  showStash: () => invoke<void>('show_stash'),
  cancelStash: () => invoke<void>('cancel_stash'),
  copiedItems: () => invoke<ListedItem[]>('copied_items'),
  clearCopiedItems: () => invoke<void>('clear_copied_items'),
  savedItems: () => invoke<ListedItem[]>('saved_items'),
  saveItem: (raw: string) => invoke<void>('save_item', { raw }),
  deleteSavedItem: (id: number) => invoke<void>('delete_saved_item', { id }),
  itemPicture: (raw: string, keptOnly = false) => invoke<string | null>('item_picture', { raw, keptOnly }),
  characterView: () => invoke<CharacterView>('character_view'),
  buildTypes: () => invoke<BuildTypeInfo[]>('build_types'),
  saveProfile: (profile: Profile) => invoke<Profile>('save_profile', { profile }),
  setActiveProfile: (id: number) => invoke<void>('set_active_profile', { id }),
  deleteProfile: (id: number) => invoke<void>('delete_profile', { id }),
  showInGameCharacter: () => invoke<void>('show_in_game_character'),
  gameView: () => invoke<GameView>('game_view'),
  startGame: () => invoke<void>('start_game'),
  cancelStart: () => invoke<void>('cancel_start'),
  showStart: () => invoke<void>('show_start'),
  openSignIn: () => invoke<void>('open_sign_in'),
  forgetSignIn: () => invoke<void>('forget_sign_in'),
  accountView: () => invoke<AccountView>('account_view'),
  readAccount: () => invoke<void>('read_account'),
  showAccount: () => invoke<void>('show_account'),
  cancelAccount: () => invoke<void>('cancel_account'),
  equip: (slot: EquipSlot, raw: string) => invoke<string | null>('equip', { slot, raw }),
  unequip: (slot: EquipSlot) => invoke<string | null>('unequip', { slot }),
  buildView: () => invoke<BuildView | null>('build_view'),
  buildCheck: () => invoke<BuildCheck | null>('build_check'),
  roadmap: () => invoke<Roadmap | null>('roadmap'),
  confirmRoadmap: (confirmed: Confirmed) => invoke<void>('confirm_roadmap', { confirmed }),
  passivesView: () => invoke<PassivesView | null>('passives_view'),
  bestMods: (slot: EquipSlot) => invoke<BestModsView | null>('best_mods', { slot }),
  campaignView: () => invoke<CampaignView>('campaign_view'),
  endgameView: () => invoke<EndgameView>('endgame_view'),
  saveProgress: (progress: Progress) => invoke<void>('save_progress', { progress }),
  trialView: () => invoke<TrialView>('trial_view'),
  saveTrial: (run: Run) => invoke<void>('save_trial', { run }),
  chooseTrial: (index: number) => invoke<void>('choose_trial', { index }),
  sekhemaView: () => invoke<SekhemaView>('sekhema_view'),
  saveSekhema: (run: SekhemaRun) => invoke<void>('save_sekhema', { run }),
  chooseSekhema: (index: number) => invoke<void>('choose_sekhema', { index }),
  relicsView: () => invoke<RelicsView>('relics_view'),
  addRelics: (text: string) => invoke<number>('add_relics', { text }),
  saveAltar: (altar: Altar) => invoke<void>('save_altar', { altar }),
  importBuild: (data: string) => invoke<void>('import_build', { data }),
  saveWants: (index: number, wants: string[]) => invoke<void>('save_wants', { index, wants }),
  removeBuild: () => invoke<void>('remove_build'),
  prices: (itemKey: string) => invoke<PriceObservation[]>('prices', { itemKey }),
  addPrice: (price: NewPrice) => invoke<void>('add_price', { price }),
  deletePrice: (id: number) => invoke<void>('delete_price', { id }),
  settingsView: () => invoke<SettingsView>('settings_view'),
  glossaryView: () => invoke<GlossaryView | null>('glossary_view'),
  importGlossary: (data: string) => invoke<void>('import_glossary', { data }),
  removeGlossary: () => invoke<void>('remove_glossary'),
  filterView: () => invoke<FilterView>('filter_view'),
  importFilter: (name: string, data: string) => invoke<void>('import_filter', { name, data }),
  removeFilter: () => invoke<void>('remove_filter'),
  saveSettings: (settings: Settings) => invoke<void>('save_settings', { settings }),
  deleteRecords: () => invoke<void>('delete_records'),
  updateView: () => invoke<UpdateView>('update_view'),
  checkUpdate: () => invoke<void>('check_update'),
  installUpdate: () => invoke<void>('install_update'),
  setAutoUpdate: (enabled: boolean) => invoke<void>('set_auto_update', { enabled }),
  setUpdateNotice: (enabled: boolean) => invoke<void>('set_update_notice', { enabled }),
  startWithWindows: () => invoke<boolean>('start_with_windows'),
  setStartWithWindows: (enabled: boolean) => invoke<void>('set_start_with_windows', { enabled }),
  takeReport: () => invoke<Report>('take_report'),
  copyReport: (png: string) => invoke<void>('copy_report', { png })
};

/** Runs `load` now and again whenever an event arrives. Use inside `onMount`. */
export function live(load: () => void, event = 'data-changed'): () => void {
  load();
  const stop = listen(event, load);
  return () => void stop.then((f) => f());
}
