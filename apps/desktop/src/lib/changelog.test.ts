import { expect, test } from 'vitest';
import tauri from '../../src-tauri/tauri.conf.json';
import { changelog, version } from './changelog.ts';

test('the version being built says what changed', () => {
  expect(version).toBe(tauri.version);
  expect(changelog[0]?.changes.length).toBeGreaterThan(0);
});

test('every version is listed once', () => {
  const versions = changelog.map((c) => c.version);
  expect(new Set(versions).size).toBe(versions.length);
});
