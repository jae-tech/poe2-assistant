// Makes tops.json from pool.json and base_items.json of
// https://repoe-fork.github.io/poe2 :
//   node crates/data-catalog/data/make-tops.mjs <base_items.json> <game version>
// For each kind of weapon and armour, what a base among the best would show with the
// best common modifiers in the middle of their ranges and 20% quality. Real
// items stay below it, so the numbers only serve to compare.
import { readFileSync, writeFileSync } from 'node:fs';

const [file, patch] = process.argv.slice(2);
if (!file || !patch) throw new Error('usage: make-tops.mjs <base_items.json> <game version>');
const bases = Object.values(JSON.parse(readFileSync(file, 'utf8'))).filter(
  // Runeforged bases are made, not found, and only some attributes have them.
  (b) => b.release_state === 'released' && !/^Rune(forged|mastered) /.test(b.name)
);
const { families } = JSON.parse(readFileSync(new URL('pool.json', import.meta.url), 'utf8'));
const QUALITY = 1.2;

/** The mean of the numbers in the best tier of a wording. */
function best(pool, side, wording) {
  const tiers = families
    .filter((f) => f.on.includes(pool) && (!side || f.side === side))
    .flatMap((f) => f.tiers)
    .filter((t) => t.lines.length === 1 && wording.test(t.lines[0]));
  const last = tiers.sort((a, b) => b.level - a.level)[0];
  if (!last) return 0;
  const numbers = last.lines[0].match(/\d+(\.\d+)?/g).map(Number);
  return numbers.reduce((a, b) => a + b, 0) / numbers.length;
}
const round = (n) => Math.round(n * 10) / 10;
/** One or two bases of a kind stand out and turn their damage into fire. */
const good = (list) => list.toSorted((a, b) => b - a)[2];
const top = (list) => Math.max(0, ...list);

const weapons = {
  bow: 'Bow', crossbow: 'Crossbow', oneHandMace: 'One Hand Mace', twoHandMace: 'Two Hand Mace',
  oneHandSword: 'One Hand Sword', twoHandSword: 'Two Hand Sword', oneHandAxe: 'One Hand Axe', twoHandAxe: 'Two Hand Axe',
  quarterstaff: 'Warstaff', spear: 'Spear', flail: 'Flail', dagger: 'Dagger', claw: 'Claw', talisman: 'Talisman', trap: 'TrapTool'
};
const armours = {
  helmet: ['Helmet'], bodyArmour: ['Body Armour'], gloves: ['Gloves'], boots: ['Boots'],
  shield: ['TowerShield', 'Targe', 'CrestShield'], buckler: ['Buckler'], focus: ['Focus']
};
const kinds = {};
for (const [pool, name] of Object.entries(weapons)) {
  const speed = 1 + best(pool, 'suffix', /^공격 속도/) / 100;
  const physical = best(pool, 'prefix', /^물리 피해 .* 추가$/);
  const increased = 1 + best(pool, 'prefix', /^물리 피해 .*% 증가$/) / 100;
  const elements = ['화염', '냉기', '번개'].map((e) => best(pool, 'prefix', new RegExp(`^${e} 피해 .* 추가$`)));
  const own = bases.filter((b) => b.item_class === name).map((b) => b.properties);
  const rate = (p) => (1000 / p.attack_time) * speed;
  kinds[pool] = {
    physicalDps: round(good(own.map((p) => ((p.physical_damage_min + p.physical_damage_max) / 2 + physical) * increased * QUALITY * rate(p)))),
    elementalDps: round(good(own.map((p) => elements.reduce((a, b) => a + b, 0) * rate(p))))
  };
}
for (const [pool, names] of Object.entries(armours)) {
  const own = bases.filter((b) => names.includes(b.item_class)).map((b) => b.properties);
  const of = (key, attribute, word) => {
    const at = ['buckler', 'focus'].includes(pool) ? pool : `${pool}_${attribute}`;
    const flat = best(at, 'prefix', new RegExp(`^${word}( 최대치)? \\+`));
    const increased = 1 + best(at, 'prefix', new RegExp(`^${word} .*% 증가$`)) / 100;
    // Only bases for one attribute, so that two halves make a whole.
    const plain = own.filter((p) => p[key] && ['armour', 'evasion', 'energy_shield'].filter((k) => p[k]).length === 1);
    return round(top(plain.map((p) => (p[key].max + flat) * increased * QUALITY)));
  };
  kinds[pool] = { armour: of('armour', 'str', '방어도'), evasion: of('evasion', 'dex', '회피'), energyShield: of('energy_shield', 'int', '에너지 보호막') };
}
const rows = Object.entries(kinds).map(([k, v]) => `  ${JSON.stringify(k)}: ${JSON.stringify(v)}`);
writeFileSync(new URL('tops.json', import.meta.url), `{"patch": ${JSON.stringify(patch)}, "kinds": {\n${rows.join(',\n')}\n}}\n`);
