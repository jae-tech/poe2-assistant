import type { GameView } from './bindings/GameView.ts';
import type { StartStep } from './bindings/StartStep.ts';

const order: StartStep[] = ['signingIn', 'checkingPc', 'starting'];

export type StepState = 'done' | 'now' | 'waiting';

/** The steps of a start, as shown while one is going on. */
export function startSteps(step: StartStep): { label: string; state: StepState }[] {
  const at = order.indexOf(step);
  return ['카카오 로그인', '지정 PC 확인', '게임 실행'].map((label, i) => ({
    label,
    state: i < at ? 'done' : i === at ? 'now' : 'waiting'
  }));
}

/** Why no character is shown yet, and what helps. */
export function missingCharacter(log: GameView['log'], hidden: string | null): string {
  if (hidden) return `지웠던 ${hidden} 캐릭터로 플레이하고 있습니다.`;
  if (log === 'missing') return '게임 기록 파일을 찾지 못했습니다. 설정에서 게임이 설치된 폴더를 알려 주세요.';
  if (log === 'off') return '게임 기록을 읽지 않게 되어 있습니다. 설정에서 켜거나 캐릭터를 직접 등록해 주세요.';
  return '계정에서 불러오거나, 게임에서 한 번 레벨업하면 여기에 캐릭터가 나타납니다.';
}
