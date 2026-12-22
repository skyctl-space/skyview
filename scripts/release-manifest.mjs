// Writes skyview-artifact.json: the one list SkyCtl (or any host) pins. Every file of the release with its sha256, size and licence.
//   node scripts/release-manifest.mjs <version> <commit> <code-dir> <pack-dir> <out.json> [<deep-pack-dir>]
// Code files are MIT (the font has its own licence, named); a pack file carries the licence its pack manifest states.
// The pack is a folder of its own (skyview-pack-X.Y.Z.tgz), so the code archive stays MIT and the data keeps its terms.
import { readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { join } from 'node:path';

const [version, commit, codeDir, packDir, out, deepDir] = process.argv.slice(2);
if (!out) { console.error('usage: release-manifest.mjs <version> <commit> <code-dir> <pack-dir> <out.json>'); process.exit(2); }
const sha = (p) => createHash('sha256').update(readFileSync(p)).digest('hex');
const LICENCE = { 'DejaVuSansMono.ttf': 'Bitstream-Vera', 'DejaVu-LICENSE.txt': 'Bitstream-Vera', 'THIRD_PARTY_LICENSES.md': 'see file', 'bodies.webp': 'CC-BY-4.0 AND LicenseRef-Public-Domain' };

const code = readdirSync(codeDir).filter((f) => f !== 'SHA256SUMS').sort().map((f) => ({
  path: `code/${f}`, sha256: sha(join(codeDir, f)), bytes: statSync(join(codeDir, f)).size, spdx: LICENCE[f] ?? 'MIT',
}));
const pm = JSON.parse(readFileSync(join(packDir, 'manifest.json'), 'utf8'));
const pack = [{ path: 'pack/manifest.json', sha256: sha(join(packDir, 'manifest.json')), bytes: statSync(join(packDir, 'manifest.json')).size, spdx: 'see the files below' }]
  .concat(pm.files.map((f) => ({ path: `pack/${f.path}`, sha256: f.sha256, bytes: f.bytes, spdx: f.spdx ?? 'see file', ...(f.optional ? { optional: true } : {}) })));
for (const f of pack.slice(1)) { // the pack manifest's own numbers must be true
  if (sha(join(packDir, f.path.slice(5))) !== f.sha256) { console.error(`${f.path}: sha256 differs from the pack manifest`); process.exit(1); }
}
// the optional deep star pack (docs/deep-stars.md): its own archive and manifest, listed with the same checks
let deep = [], dm = null;
if (deepDir) {
  dm = JSON.parse(readFileSync(join(deepDir, 'manifest.json'), 'utf8'));
  deep = [{ path: 'pack-deep/manifest.json', sha256: sha(join(deepDir, 'manifest.json')), bytes: statSync(join(deepDir, 'manifest.json')).size, spdx: 'see the files below' }]
    .concat(dm.files.map((f) => ({ path: `pack-deep/${f.path}`, sha256: f.sha256, bytes: f.bytes, spdx: f.spdx ?? 'see file', ...(f.optional ? { optional: true } : {}) })));
  for (const f of deep.slice(1)) {
    if (sha(join(deepDir, f.path.slice(10))) !== f.sha256) { console.error(`${f.path}: sha256 differs from the deep pack manifest`); process.exit(1); }
  }
}
const m = {
  format: 'skyview-artifact', format_version: 1, name: 'skyview', version, commit,
  licence_note: 'The skyview code is MIT. The pack files carry their own licences (spdx per file); the star data is ESA CC BY-NC 3.0 IGO (non-commercial). See docs/data-sources.md.',
  archives: [
    { path: `skyview-${version}.tgz`, contains: 'code/', note: 'wasm, JS glue, sky-view.js, sky-view.d.ts, the font, the licence texts, SHA256SUMS' },
    { path: `skyview-pack-${version}.tgz`, contains: 'pack/', note: 'the data pack (docs/pack-format.md), its own licences in pack/licenses/' },
    ...(deepDir ? [{ path: `skyview-pack-deep-${version}.tgz`, contains: 'pack-deep/', note: 'the optional deep star pack (docs/deep-stars.md), its own manifest; ESA CC BY-NC 3.0 IGO' }] : []),
  ],
  pack: { pack_version: pm.pack_version, format_version: pm.format_version },
  files: [...code, ...pack, ...deep],
};
writeFileSync(out, JSON.stringify(m, null, 2) + '\n');
console.log(`${out}: ${m.files.length} files`);
