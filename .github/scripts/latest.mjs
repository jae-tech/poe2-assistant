// Writes the file installed apps read to find a new version.
// node latest.mjs <version> <signature file> <installer address>
import { readFileSync } from 'node:fs';

const [version, signature, url] = process.argv.slice(2);
const changelog = JSON.parse(readFileSync(new URL('../../apps/desktop/changelog.json', import.meta.url), 'utf8'));
const release = changelog.find((r) => r.version === version);
if (!release) throw new Error(`changelog.json says nothing about ${version}`);

// Installed apps read these headings again, see `notes` in update.rs.
const part = (heading, lines) => (lines.length ? [[heading, ...lines.map((l) => `- ${l}`)].join('\n')] : []);
const notes = [...part('새 기능', release.added), ...part('버그 수정', release.fixed)].join('\n\n');

console.log(
  JSON.stringify(
    {
      version,
      notes,
      pub_date: new Date().toISOString(),
      platforms: { 'windows-x86_64': { signature: readFileSync(signature, 'utf8').trim(), url } }
    },
    null,
    2
  )
);
