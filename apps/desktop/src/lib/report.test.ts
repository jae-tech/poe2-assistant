import { expect, test } from 'vitest';
import { version } from './changelog.ts';
import { reportLines, wrapped } from './report.ts';

const now = new Date(2026, 11, 26, 9, 5, 7);

test('the version, the screen and the failures are written under the picture', () => {
  const problems = [{ at: now.getTime(), text: 'endgame_view: not\n  allowed', times: 3 }];
  expect(reportLines({ picture: '', error: null, problems }, '/guide/endgame', now)).toEqual([
    `POE2 Companion ${version}, 화면 /guide/endgame, 2026-12-26 09:05:07`,
    '오류 기록 (최근 것부터)',
    '09:05:07 (3번) endgame_view: not allowed'
  ]);
});

test('a report without a picture says why', () => {
  const lines = reportLines({ picture: null, error: '캡처 실패', problems: [] }, '/', now);
  expect(lines.slice(1)).toEqual(['화면 없음: 캡처 실패', '오류 기록 없음']);
});

test('long lines break without losing a letter', () => {
  const lines = wrapped('C:\\Users\\someone\\companion.db', (l) => l.length <= 10);
  expect(lines.every((l) => l.length <= 10)).toBe(true);
  expect(lines.join('')).toBe('C:\\Users\\someone\\companion.db');
});
