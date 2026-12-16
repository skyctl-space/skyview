// Licence checks that the language tools cannot do (see docs/guide/contributing.md, "Licences"):
//  1. every bundled non-code asset (any file under an assets/ or data/ folder) is named in THIRD_PARTY_LICENSES.md;
//  2. every entry of a data-source manifest (sources.json) carries a licence name, an SPDX id on the allow-list, and a
//     licence URL; share-alike data (CC-BY-SA-*) must be marked "separate_file": true;
//  3. a package folder or tarball (--package <dir> | --tarball <file>) contains the licence texts.
import { readFileSync, existsSync, readdirSync } from 'node:fs';
import { execFileSync } from 'node:child_process';

// SPDX ids allowed for DATA (not code: code is checked by cargo-deny and license-checker). CC-BY-SA is allowed only as its own file.
export const DATA_ALLOW = ['CC0-1.0', 'CC-BY-4.0', 'CC-BY-3.0', 'CC-BY-SA-4.0', 'CC-BY-SA-3.0', 'ODbL-1.0', 'BSD-3-Clause', 'BSD-2-Clause', 'MIT', 'Apache-2.0', 'LicenseRef-ESA-public-use', 'LicenseRef-Public-Domain'];
const SHARE_ALIKE = /^CC-BY-SA-|^ODbL/;
const REQUIRED_TEXTS = ['LICENSE', 'THIRD_PARTY_LICENSES.md', 'DejaVu-LICENSE.txt'];
let bad = 0;
const fail = (m) => { console.error(m); bad++; };

const tracked = execFileSync('git', ['ls-files'], { encoding: 'utf8' }).split('\n').filter(Boolean);
const third = readFileSync('THIRD_PARTY_LICENSES.md', 'utf8');
// 1. assets
for (const f of tracked) {
  if (!/(^|\/)(assets|data)\//.test(f)) continue;
  if (/(^|\/)(data)\/.*\.(svs|svo|svl|svn)$/.test(f) || /LICENSE|NOTICE|README/i.test(f.split('/').pop())) continue; // generated pack files are covered by sources.json
  if (!third.includes(f)) fail(`${f}: bundled asset not listed in THIRD_PARTY_LICENSES.md`);
}
// 2. sources.json
for (const f of tracked.filter((x) => x.endsWith('sources.json'))) {
  const j = JSON.parse(readFileSync(f, 'utf8'));
  for (const s of j.sources ?? []) {
    const id = s.id ?? '(no id)';
    if (!s.license || !s.spdx || !s.license_url) fail(`${f}: source ${id} needs license, spdx and license_url`);
    else if (!DATA_ALLOW.includes(s.spdx)) fail(`${f}: source ${id} has SPDX ${s.spdx}, not on the data allow-list (${DATA_ALLOW.join(', ')})`);
    else if (SHARE_ALIKE.test(s.spdx) && s.separate_file !== true) fail(`${f}: source ${id} is share-alike (${s.spdx}) and must be marked "separate_file": true`);
    if (SHARE_ALIKE.test(s.spdx ?? '') && !s.license_file) fail(`${f}: share-alike source ${id} needs a license_file shipped next to its data`);
  }
}
// 3. package
const a = process.argv;
const need = (names, where) => REQUIRED_TEXTS.forEach((t) => { if (!names.some((n) => n === t || n.endsWith('/' + t))) fail(`${where}: licence text ${t} missing`); });
if (a.includes('--package')) { const d = a[a.indexOf('--package') + 1]; need(existsSync(d) ? readdirSync(d) : [], d); }
if (a.includes('--tarball')) { const t = a[a.indexOf('--tarball') + 1]; need(execFileSync('tar', ['tzf', t], { encoding: 'utf8' }).split('\n'), t); }
if (bad) process.exit(1);
console.log('licence checks ok');
