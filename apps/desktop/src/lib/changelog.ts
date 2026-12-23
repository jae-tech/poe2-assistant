import releases from '../../changelog.json';

/** What changed in one version, as the player reads it. */
export interface Release {
  version: string;
  date: string;
  added: string[];
  fixed: string[];
}

/** Newest first. The first one is the version this app was built as. */
export const changelog: Release[] = releases;
export const version = releases[0]!.version;
