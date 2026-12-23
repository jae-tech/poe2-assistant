import { expect, test } from 'vitest';
import { missingCharacter, startSteps } from './start.ts';

test('steps before the current one are done', () => {
  expect(startSteps('checkingPc').map((s) => s.state)).toEqual(['done', 'now', 'waiting']);
});

test('a missing character says what to do', () => {
  expect(missingCharacter('missing', null)).toContain('폴더');
  expect(missingCharacter('noCharacter', null)).toContain('레벨업');
  expect(missingCharacter('found', '사냥꾼')).toContain('사냥꾼');
});
