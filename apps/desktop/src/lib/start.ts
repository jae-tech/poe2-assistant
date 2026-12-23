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
  if (hidden) return `${hidden} 캐릭터로 플레이 중이지만, 앱에서는 삭제한 캐릭터입니다.`;
  if (log === 'missing') return '게임 로그 파일을 찾지 못했습니다. 설정에서 게임 설치 폴더를 지정해 주세요.';
  if (log === 'off') return '게임 로그에서 캐릭터 불러오기가 꺼져 있습니다. 설정에서 켜거나 캐릭터를 직접 등록해 주세요.';
  return '계정에서 불러오거나 게임에서 레벨업하면 캐릭터가 자동으로 등록됩니다.';
}
