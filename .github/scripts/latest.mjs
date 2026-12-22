// Writes the file installed apps read to find a new version.
// node latest.mjs <version> <signature file> <installer address>
import { readFileSync } from 'node:fs';

const [version, signature, url] = process.argv.slice(2);
const changelog = JSON.parse(readFileSync(new URL('../../apps/desktop/changelog.json', import.meta.url), 'utf8'));
const release = changelog.find((r) => r.version === version);
if (!release) throw new Error(`changelog.json says nothing about ${version}`);

console.log(
  JSON.stringify(
    {
      version,
      notes: release.changes.map((c) => `- ${c}`).join('\n'),
      pub_date: new Date().toISOString(),
      platforms: { 'windows-x86_64': { signature: readFileSync(signature, 'utf8').trim(), url } }
    },
    null,
    2
  )
);
