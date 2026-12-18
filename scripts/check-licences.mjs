// Licence checks that the language tools cannot do (see docs/guide/contributing.md, "Licences"):
//  1. every bundled non-code asset (any file under an assets/ or data/ folder) is named in THIRD_PARTY_LICENSES.md;
//  2. every entry of a data-source manifest (sources.json) carries a licence name, an SPDX id on the allow-list, and a
//     licence URL; share-alike data (CC-BY-SA-*) must be marked "separate_file": true;
//  3. a package folder or tarball (--package <dir> | --tarball <file>) contains the licence texts.
import { readFileSync, existsSync, readdirSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';

// SPDX ids allowed for DATA (not code: code is checked by cargo-deny and license-checker). CC-BY-SA is allowed only as its own file.
const NON_COMMERCIAL = /-NC-/;
export const DATA_ALLOW = ['CC0-1.0', 'CC-BY-4.0', 'CC-BY-3.0', 'CC-BY-SA-4.0', 'CC-BY-SA-3.0', 'CC-BY-SA-3.0-IGO', 'ODbL-1.0', 'CC-BY-NC-3.0-IGO', 'CC-BY-NC-SA-4.0', 'BSD-3-Clause', 'BSD-2-Clause', 'MIT', 'Apache-2.0', 'LicenseRef-ESA-public-use', 'LicenseRef-Public-Domain', 'LicenseRef-Terms-Unconfirmed'];
const SHARE_ALIKE = /-SA-|^ODbL/;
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
  // the mirror release (ADR 0015): a named release, and every mirrored file pinned by a sha256 and covered by a licence entry
  if (j.mirror) {
    if (!/^[\w.-]+\/[\w.-]+$/.test(j.mirror.repo ?? '')) fail(`${f}: mirror.repo is not owner/name`);
    if (!/^data-sources-\d{4}-\d{2}$/.test(j.mirror.tag ?? '')) fail(`${f}: mirror.tag must look like data-sources-YYYY-MM`);
    const names = new Set();
    for (const s of j.sources ?? []) for (const d of s.downloads ?? []) {
      if (!s.license || !s.spdx) fail(`${f}: ${d.file} is mirrored but source ${s.id} has no licence entry`);
      if (!/^[0-9a-f]{64}$/.test(d.sha256 ?? '')) fail(`${f}: ${d.file} is mirrored and needs its pinned sha256`);
      if (names.has(d.file) || /[\/]/.test(d.file)) fail(`${f}: mirrored file name ${d.file} is duplicated or has a path`);
      names.add(d.file);
      if (s.license_file && NON_COMMERCIAL.test(s.spdx) && !existsSync(f.replace(/[^/]*$/, '') + s.license_file)) fail(`${f}: licence file ${s.license_file} of source ${s.id} is missing`);
    }
  }
  for (const s of j.sources ?? []) {
    const id = s.id ?? '(no id)';
    if (!s.license || !s.spdx || !s.license_url) fail(`${f}: source ${id} needs license, spdx and license_url`);
    else if (!DATA_ALLOW.includes(s.spdx)) fail(`${f}: source ${id} has SPDX ${s.spdx}, not on the data allow-list (${DATA_ALLOW.join(', ')})`);
    else if (SHARE_ALIKE.test(s.spdx) && s.separate_file !== true) fail(`${f}: source ${id} is share-alike (${s.spdx}) and must be marked "separate_file": true`);
    if (NON_COMMERCIAL.test(s.spdx ?? '') && (s.non_commercial !== true || s.separate_file !== true || !s.license_file)) fail(`${f}: non-commercial source ${id} needs "non_commercial": true, "separate_file": true and a license_file`);
    if (!s.attribution) fail(`${f}: source ${id} needs the credit line in "attribution"`);
    if (SHARE_ALIKE.test(s.spdx ?? '') && !s.license_file) fail(`${f}: share-alike source ${id} needs a license_file shipped next to its data`);
  }
}
// 3. package
const a = process.argv;
const need = (names, where) => REQUIRED_TEXTS.forEach((t) => { if (!names.some((n) => n === t || n.endsWith('/' + t))) fail(`${where}: licence text ${t} missing`); });
if (a.includes('--package')) { const d = a[a.indexOf('--package') + 1]; need(existsSync(d) ? readdirSync(d) : [], d); }
if (a.includes('--tarball')) { const t = a[a.indexOf('--tarball') + 1]; need(execFileSync('tar', ['tzf', t], { encoding: 'utf8' }).split('\n'), t); }
// 4. a built pack (--pack <dir>): every file is there with its sha256, every source is on the allow-list, a share-alike file
// names only share-alike sources and ships its licence text, and a synthetic file is announced in the manifest notice
if (a.includes('--pack')) {
  const d = a[a.indexOf('--pack') + 1];
  const m = JSON.parse(readFileSync(`${d}/manifest.json`, 'utf8'));
  const sp = Object.fromEntries(m.sources.map((x) => [x.id, x]));
  for (const x of m.sources) {
    if (!DATA_ALLOW.includes(x.spdx) || !x.license || !x.attribution) fail(`pack source ${x.id}: bad licence fields`);
    if (NON_COMMERCIAL.test(x.spdx) && x.non_commercial !== true) fail(`pack source ${x.id}: non-commercial licence without the non_commercial flag`);
  }
  const licTexts = m.files.filter((f) => f.role === 'license');
  for (const f of m.files) {
    if (!existsSync(`${d}/${f.path}`)) { fail(`pack file ${f.path} missing`); continue; }
    if (createHash('sha256').update(readFileSync(`${d}/${f.path}`)).digest('hex') !== f.sha256) fail(`pack file ${f.path}: sha256 differs from the manifest`);
    if (f.role !== 'license' && !DATA_ALLOW.includes(f.spdx)) fail(`pack file ${f.path}: spdx ${f.spdx} not allowed`);
    if (SHARE_ALIKE.test(f.spdx ?? '')) {
      if (f.sources.some((i) => sp[i]?.spdx !== f.spdx)) fail(`share-alike file ${f.path} merges a source with other terms`);
      if (!licTexts.some((l) => l.spdx === f.spdx && l.sources.some((i) => f.sources.includes(i)))) fail(`share-alike file ${f.path} has no licence text in the pack`);
    }
    if (NON_COMMERCIAL.test(f.spdx ?? '') && !m.notice.includes('NC')) fail(`non-commercial file ${f.path} but the manifest notice does not say so`);
    if (f.role !== 'license' && !(f.sources ?? []).length) fail(`pack file ${f.path} names no source`);
    if (f.synthetic && !m.notice) fail(`synthetic file ${f.path} but no manifest notice`);
  }
}
if (bad) process.exit(1);
console.log('licence checks ok');
