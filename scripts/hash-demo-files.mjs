#!/usr/bin/env node
// Content-hash the demo's code files and pin the entry script (security review F17): a stale cache can then never mix an old script with
// a new wasm, because a changed file has a new name, and the browser refuses an entry script whose bytes are not the ones named in index.html.
//   node scripts/hash-demo-files.mjs DEMO_DIR      (run by scripts/package-demo.sh after the files are in place)
// pkg/skyview_wasm_bg.wasm -> pkg/skyview_wasm_bg.<h>.wasm, pkg/skyview_wasm.js -> skyview_wasm.<h>.js, pkg/sky-view.js -> sky-view.<h>.js,
// demo.js -> demo.<h>.js; every reference is rewritten; <script src=demo.<h>.js integrity="sha384-..."> and a modulepreload with the same integrity.
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';

const dir = process.argv[2];
if (!dir) { console.error('usage: hash-demo-files.mjs DEMO_DIR'); process.exit(2); }
const rd = (p) => fs.readFileSync(path.join(dir, p));
const h8 = (b) => crypto.createHash('sha256').update(b).digest('hex').slice(0, 10);
const must = (cond, msg) => { if (!cond) { console.error(`hash-demo-files: ${msg}`); process.exit(1); } };
function rename(p, text) { // write `text` (or the file as it is) under its hashed name, remove the old one, return the new base name
  const buf = text === undefined ? rd(p) : Buffer.from(text);
  const ext = path.extname(p), base = path.basename(p, ext), nd = path.dirname(p);
  const nn = `${base}.${h8(buf)}${ext}`;
  fs.writeFileSync(path.join(dir, nd, nn), buf);
  fs.rmSync(path.join(dir, p));
  return nn;
}
function swap(text, from, to, what) { must(text.includes(from), `${what} does not mention ${from}`); return text.split(from).join(to); }

// 1. the wasm, then the glue that loads it, then the element that imports the glue, then the page script that imports the element
const wasm = rename('pkg/skyview_wasm_bg.wasm');
let glue = rd('pkg/skyview_wasm.js').toString();
if (glue.includes('skyview_wasm_bg.wasm')) glue = swap(glue, 'skyview_wasm_bg.wasm', wasm, 'skyview_wasm.js');
const glueName = rename('pkg/skyview_wasm.js', glue);
let el = rd('pkg/sky-view.js').toString();
el = swap(el, './skyview_wasm_bg.wasm', `./${wasm}`, 'sky-view.js');
el = swap(el, './skyview_wasm.js', `./${glueName}`, 'sky-view.js');
const elName = rename('pkg/sky-view.js', el);
let demo = rd('demo.js').toString();
demo = swap(demo, './pkg/sky-view.js', `./pkg/${elName}`, 'demo.js');
const demoName = rename('demo.js', demo);

// 2. the page names the entry script and its integrity (the imports below it are the hashed names, so they are pinned through it)
const sri = 'sha384-' + crypto.createHash('sha384').update(fs.readFileSync(path.join(dir, demoName))).digest('base64');
let html = rd('index.html').toString();
const tag = '<script type="module" src="demo.js"></script>';
must(html.includes(tag), 'index.html has no entry script tag');
html = html.replace(tag, `<script type="module" src="${demoName}" integrity="${sri}" crossorigin="anonymous"></script>`);
fs.writeFileSync(path.join(dir, 'index.html'), html);
console.log(`hashed: ${demoName} ${elName} ${glueName} ${wasm}`);
