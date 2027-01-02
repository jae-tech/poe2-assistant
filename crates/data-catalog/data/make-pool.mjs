// Makes pool.json from a checkout of https://github.com/repoe-fork/poe2:
//   node crates/data-catalog/data/make-pool.mjs <checkout> <game version>
// Only what rare items roll by themselves: no essence, desecrated or
// corrupted modifiers, and none that need a special base.
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const [checkout, patch] = process.argv.slice(2);
if (!checkout || !patch) throw new Error('usage: make-pool.mjs <checkout> <game version>');
const read = (file) => JSON.parse(readFileSync(join(checkout, 'data', file), 'utf8'));
const mods = read('mods.json');
const korean = read('Korean/mods.json');

const ATTRIBUTES = ['str', 'dex', 'int', 'str_dex', 'str_int', 'dex_int', 'str_dex_int'];
const oneHand = (tag) => [tag, 'one_hand_weapon', 'onehand', 'weapon'];
const twoHand = (tag) => [tag, 'two_hand_weapon', 'twohand', 'weapon'];
const ranged = (tag) => [...twoHand(tag), 'ranged'];

/** The tags of an ordinary base, by pool. */
const pools = {
  ring: ['ring'],
  amulet: ['amulet'],
  belt: ['belt'],
  quiver: ['quiver'],
  focus: ['int_armour', 'focus', 'armour'],
  buckler: ['dex_armour', 'dex_shield', 'buckler', 'shield', 'armour'],
  shield_str: ['str_armour', 'str_shield', 'shield', 'armour'],
  shield_str_dex: ['str_dex_armour', 'str_dex_shield', 'targe', 'shield', 'armour'],
  shield_str_int: ['str_int_armour', 'str_int_shield', 'crest', 'shield', 'armour'],
  oneHandMace: oneHand('mace'),
  oneHandSword: oneHand('sword'),
  oneHandAxe: oneHand('axe'),
  spear: oneHand('spear'),
  flail: oneHand('flail'),
  dagger: oneHand('dagger'),
  claw: oneHand('claw'),
  twoHandMace: twoHand('mace'),
  twoHandSword: twoHand('sword'),
  twoHandAxe: twoHand('axe'),
  quarterstaff: twoHand('warstaff'),
  talisman: twoHand('talisman'),
  bow: ranged('bow'),
  crossbow: ranged('crossbow'),
  trap: ranged('trap'),
  wand: ['wand', 'onehand'],
  staff: ['staff', 'twohand'],
  sceptre: ['sceptre', 'onehand']
};
for (const [pool, tag] of [['helmet', 'helmet'], ['bodyArmour', 'body_armour'], ['gloves', 'gloves'], ['boots', 'boots']])
  for (const a of ATTRIBUTES) pools[`${pool}_${a}`] = [`${a}_armour`, tag, 'armour'];

/** The first tag of the modifier that the base has decides. */
const rolls = (mod, tags) =>
  (mod.spawn_weights.find((w) => w.tag === 'default' || tags.includes(w.tag))?.weight ?? 0) > 0;
/** `[Physical|물리]` is a link in the game; the item only shows the last part. */
const plain = (text) => text.replace(/\[(?:[^\]|]*\|)?([^\]]*)\]/g, '$1');
const RANGE = /[+-]?\(?-?[\d.]+(?:-[\d.]+\))?/g;

const families = new Map();
for (const [id, mod] of Object.entries(mods)) {
  if (mod.domain !== 'item' || !['prefix', 'suffix'].includes(mod.generation_type)) continue;
  const on = Object.keys(pools).filter((p) => rolls(mod, pools[p]));
  if (!on.length) continue;
  const lines = plain(korean[id].text).split('\n');
  const key = JSON.stringify([mod.generation_type, mod.groups[0], on, lines.map((l) => l.replace(RANGE, '#'))]);
  const family = families.get(key) ?? { side: mod.generation_type, group: mod.groups[0], on, tiers: [] };
  family.tiers.push({ level: mod.required_level, lines });
  families.set(key, family);
}
const list = [...families.values()];
for (const f of list) f.tiers.sort((a, b) => a.level - b.level);
const rows = list.map((f) => `  ${JSON.stringify(f)}`).join(',\n');
writeFileSync(
  new URL('pool.json', import.meta.url),
  `{"patch": ${JSON.stringify(patch)}, "families": [\n${rows}\n]}\n`
);
console.log(`${list.length} families`);
