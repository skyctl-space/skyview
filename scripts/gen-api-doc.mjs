// Generates docs/guide/api-reference.md from the TypeScript declarations (the single source of the public surface).
import { readFileSync, writeFileSync } from 'node:fs';
const dts = readFileSync('crates/skyview-wasm/js/sky-view.d.ts', 'utf8').trim();
const out = `# API reference

Generated from \`crates/skyview-wasm/js/sky-view.d.ts\` by \`node scripts/gen-api-doc.mjs\` (CI checks it is current). The prose is in [api](../api.md).

\`\`\`ts
${dts}
\`\`\`
`;
if (process.argv.includes('--check')) {
  let cur = ''; try { cur = readFileSync('docs/guide/api-reference.md', 'utf8'); } catch {}
  if (cur !== out) { console.error('docs/guide/api-reference.md is out of date: run node scripts/gen-api-doc.mjs'); process.exit(1); }
} else writeFileSync('docs/guide/api-reference.md', out);
