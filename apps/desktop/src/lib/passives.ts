import type { PassivesView } from './bindings/PassivesView.ts';

/** Equal names as one entry with their number, in the order they first appear. */
export function counted(rows: { name: string }[]): { name: string; count: number }[] {
  const counts = new Map<string, number>();
  for (const { name } of rows) counts.set(name, (counts.get(name) ?? 0) + 1);
  return [...counts].map(([name, count]) => ({ name, count }));
}

/** What the number of passives says about points not used or not claimed. */
export function pointNotes(view: PassivesView): string[] {
  if (!view.whole) return [];
  const left = view.fromLevels + view.fromQuests - view.used;
  if (left > 0) return [`쓰지 않은 포인트가 ${left}점 있는 것 같습니다.`];
  if (left < 0) {
    return [
      `찍은 패시브가 포인트보다 ${-left}개 많습니다. 되돌린 기록이 게임 로그에 없거나, 가이드에 표시하지 않은 퀘스트 보상이 있거나, 무기 세트마다 다른 패시브를 찍은 경우입니다.`
    ];
  }
  return [];
}
