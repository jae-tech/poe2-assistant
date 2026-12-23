import { expect, test } from 'vitest';
import tauri from '../../src-tauri/tauri.conf.json';
import { changelog, version } from './changelog.ts';

test('the version being built says what changed', () => {
  expect(version).toBe(tauri.version);
  expect([...changelog[0]!.added, ...changelog[0]!.fixed]).not.toEqual([]);
});

test('every line is short enough to say one thing', () => {
  const long = changelog.flatMap((c) => [...c.added, ...c.fixed]).filter((l) => l.length > 40);
  expect(long).toEqual([]);
});

test('every version is listed once', () => {
  const versions = changelog.map((c) => c.version);
  expect(new Set(versions).size).toBe(versions.length);
});
