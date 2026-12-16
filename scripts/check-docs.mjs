// Docs checks without tooling: every relative link in Markdown resolves, every ADR has the required headings.
import { readFileSync, readdirSync, statSync, existsSync } from 'node:fs';
import { join, dirname, resolve } from 'node:path';
const files = [];
const walk = (d) => { for (const n of readdirSync(d)) { const p = join(d, n); if (n === 'node_modules' || n === 'target' || n.startsWith('.git')) continue; if (statSync(p).isDirectory()) walk(p); else if (p.endsWith('.md')) files.push(p); } };
walk('docs'); files.push('README.md');
let bad = 0;
for (const f of files) {
  const text = readFileSync(f, 'utf8').replace(/```[\s\S]*?```/g, '');
  for (const m of text.matchAll(/\]\(([^)\s]+)\)/g)) {
    let l = m[1]; if (/^(https?:|mailto:|#)/.test(l)) continue;
    l = l.split('#')[0]; if (!l) continue;
    if (!existsSync(resolve(dirname(f), decodeURIComponent(l)))) { console.error(`${f}: broken link ${m[1]}`); bad++; }
  }
}
for (const n of readdirSync('docs/adr')) {
  if (!/^\d{4}-.*\.md$/.test(n)) continue;
  const t = readFileSync(join('docs/adr', n), 'utf8');
  const need = [/^# \d{4}\. .+/m, /^- Status: .+/m, /^- Date: \d{4}-\d\d-\d\d/m, /^## Context/m, /^## Decision/m, /^## Alternatives considered/m, /^## Consequences/m];
  need.forEach((r) => { if (!r.test(t)) { console.error(`docs/adr/${n}: missing ${r}`); bad++; } });
  if (!readFileSync('docs/adr/README.md', 'utf8').includes(`(${n})`)) { console.error(`docs/adr/${n}: not in the ADR index`); bad++; }
}
if (bad) process.exit(1);
console.log(`docs ok: ${files.length} files`);
