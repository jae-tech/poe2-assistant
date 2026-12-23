import type { BuildGem } from './bindings/BuildGem.ts';
import type { BuildSkill } from './bindings/BuildSkill.ts';

export type GemChange = { skill: string; add: string[]; drop: string[] };
export type GemStep = { level: number; changes: GemChange[] };

const inUse = (g: BuildGem, level: number) => g.minLevel <= level && level <= g.maxLevel;

/** The skills in use at `level`, and what changes after it. Without a level, every skill. */
export function gemsAt(skills: BuildSkill[], level: number | null): { now: BuildSkill[]; next: GemStep[] } {
  if (level === null) return { now: skills, next: [] };
  const at = (n: number) =>
    skills
      .filter((s) => inUse(s.gem, n))
      .map((s) => ({ gem: s.gem, supports: s.supports.filter((g) => inUse(g, n)) }));

  const all = skills.flatMap((s) => [s.gem, ...s.supports]);
  const starts = new Set(all.flatMap((g) => [g.minLevel, g.maxLevel + 1]));
  const next = [...starts]
    .filter((n) => n > level && n <= 100)
    .sort((a, b) => a - b)
    .map((n) => ({ level: n, changes: skills.flatMap((s) => change(s, n)) }))
    .filter((step) => step.changes.length);
  return { now: at(level), next };
}

/** What is different about `skill` at level `n`, compared with the level before. */
function change(skill: BuildSkill, n: number): GemChange[] {
  const [before, after] = [inUse(skill.gem, n - 1), inUse(skill.gem, n)];
  const { name } = skill.gem;
  if (!before && !after) return [];
  if (!after) return [{ skill: name, add: [], drop: ['스킬 젬'] }];
  const names = (at: number, not: number) =>
    skill.supports.filter((g) => inUse(g, at) && !inUse(g, not)).map((g) => g.name);
  if (!before) {
    const supports = skill.supports.filter((g) => inUse(g, n)).map((g) => g.name);
    return [{ skill: name, add: ['스킬 젬', ...supports], drop: [] }];
  }
  const [add, drop] = [names(n, n - 1), names(n - 1, n)];
  return add.length || drop.length ? [{ skill: name, add, drop }] : [];
}
