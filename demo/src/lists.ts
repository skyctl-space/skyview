// The demo's own objects and observation list: the data rules, with no DOM. The component keeps nothing; this page keeps the
// person's objects in localStorage (and says so). Text from an import is another person's text: it is cleaned, capped and shown
// with textContent only (security review F3, F4).
import type { SkyUserObject } from '../../examples/pkg/sky-view';

export const FORMAT = 'skyview-list';
export const VERSION = 1;
export const MAX_BYTES = 1 << 20;
export const MAX_OBJECTS = 5000;
export const MAX_LIST = 5000;
export const MAX_NAME = 120;
export const MAX_NOTE = 500;

export interface Store { objects: SkyUserObject[]; list: string[]; labels: Record<string, string>; path: boolean }
export const empty = (): Store => ({ objects: [], list: [], labels: {}, path: true });

// the ids of things the pack knows: dso:M 31, star:32349, body:Moon (never user:, those are made here)
const KNOWN_ID = /^(dso|star|body):[A-Za-z0-9 .+\-_/]{1,60}$/;
const USER_ID = /^user:[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
export const isUserId = (s: unknown): s is string => typeof s === 'string' && USER_ID.test(s);
export const isKnownId = (s: unknown): s is string => typeof s === 'string' && KNOWN_ID.test(s);

export function newId(): string {
  const c = (globalThis as { crypto?: Crypto }).crypto;
  if (c?.randomUUID) return `user:${c.randomUUID()}`;
  const b = new Uint8Array(16); c!.getRandomValues(b);
  b[6] = (b[6] & 0x0f) | 0x40; b[8] = (b[8] & 0x3f) | 0x80;
  const h = [...b].map((x) => x.toString(16).padStart(2, '0')).join('');
  return `user:${h.slice(0, 8)}-${h.slice(8, 12)}-${h.slice(12, 16)}-${h.slice(16, 20)}-${h.slice(20)}`;
}

/** Text from a person or a file: no control characters, no line separators, no lone surrogates, trimmed, at most `max` characters. */
export function cleanText(v: unknown, max: number): string {
  if (typeof v !== 'string') return '';
  let s = v.replace(/[\u0000-\u001f\u007f-\u009f\u2028\u2029]/g, ' ');
  let w = '';
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    if (c >= 0xd800 && c <= 0xdbff && i + 1 < s.length && (s.charCodeAt(i + 1) & 0xfc00) === 0xdc00) { w += s[i] + s[i + 1]; i++; }
    else w += c >= 0xd800 && c <= 0xdfff ? String.fromCharCode(0xfffd) : s[i];
  }
  s = w;
  s = s.replace(/\s+/g, ' ').trim();
  return [...s].slice(0, max).join('');
}

const finite = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v);

/** One object, from a form or a file; null when it is not a valid place. The id is never taken from outside. */
export function makeObject(o: { name?: unknown; ra_deg?: unknown; dec_deg?: unknown; kind?: unknown; note?: unknown }): SkyUserObject | null {
  const name = cleanText(o.name, MAX_NAME);
  if (!name || !finite(o.ra_deg) || !finite(o.dec_deg)) return null;
  if (o.ra_deg < 0 || o.ra_deg >= 360 || o.dec_deg < -90 || o.dec_deg > 90) return null;
  const r: SkyUserObject = { id: newId(), name, ra_deg: o.ra_deg, dec_deg: o.dec_deg };
  const kind = cleanText(o.kind, 40), note = cleanText(o.note, MAX_NOTE);
  if (kind) r.kind = kind;
  if (note) r.note = note;
  return r;
}

export function exportJson(s: Store): string {
  return JSON.stringify({
    format: FORMAT, version: VERSION,
    objects: s.objects.map((o) => ({ id: o.id, name: o.name, ra_deg: o.ra_deg, dec_deg: o.dec_deg, kind: o.kind, note: o.note })),
    list: { ids: s.list, path: s.path, labels: s.labels },
  }, null, 2);
}

export type ImportResult = { ok: true; objects: SkyUserObject[]; list: string[]; labels: Record<string, string>; path: boolean; skipped: number }
  | { ok: false; error: 'too_big' | 'not_json' | 'not_ours' | 'version' | 'too_many' };

/** Read an exported file. Ids of objects are NEVER kept: each gets a new `user:<uuid>`, and the list is rewritten through the map; an
 * id that is neither one of the file's own objects nor a plain `dso:`, `star:` or `body:` id is dropped. */
export function parseImport(text: string): ImportResult {
  if (text.length > MAX_BYTES) return { ok: false, error: 'too_big' };
  let j: unknown;
  try { j = JSON.parse(text); } catch { return { ok: false, error: 'not_json' }; }
  if (!j || typeof j !== 'object' || (j as { format?: unknown }).format !== FORMAT) return { ok: false, error: 'not_ours' };
  const d = j as { version?: unknown; objects?: unknown; list?: { ids?: unknown; path?: unknown; labels?: unknown } };
  if (d.version !== VERSION) return { ok: false, error: 'version' };
  const objs = Array.isArray(d.objects) ? d.objects : [];
  const ids = Array.isArray(d.list?.ids) ? (d.list!.ids as unknown[]) : [];
  if (objs.length > MAX_OBJECTS || ids.length > MAX_LIST) return { ok: false, error: 'too_many' };
  const map = new Map<string, string>(); // the file's id -> the new id
  const objects: SkyUserObject[] = [];
  let skipped = 0;
  for (const raw of objs) {
    const r = raw && typeof raw === 'object' ? (raw as Record<string, unknown>) : {};
    const o = makeObject(r);
    if (!o) { skipped++; continue; }
    if (typeof r.id === 'string' && !map.has(r.id)) map.set(r.id, o.id);
    objects.push(o);
  }
  const list: string[] = [];
  for (const id of ids) {
    if (typeof id === 'string' && map.has(id)) list.push(map.get(id)!);
    else if (isKnownId(id)) list.push(id);
    else skipped++;
  }
  const labels: Record<string, string> = Object.create(null);
  const lj = d.list?.labels;
  if (lj && typeof lj === 'object') {
    for (const id of list) {
      if (isUserId(id)) continue;
      const v = (lj as Record<string, unknown>)[id];
      const t = cleanText(v, MAX_NAME);
      if (t) labels[id] = t;
    }
  }
  return { ok: true, objects, list, labels: { ...labels }, path: d.list?.path !== false, skipped };
}

/** The store from localStorage text: whatever is wrong is dropped (the same rules as an import, ids kept when they are valid). */
export function loadStore(text: string | null): Store {
  const s = empty();
  if (!text || text.length > MAX_BYTES) return s;
  let j: { objects?: unknown; list?: unknown; labels?: unknown; path?: unknown };
  try { j = JSON.parse(text); } catch { return s; }
  if (!j || typeof j !== 'object') return s;
  const seen = new Set<string>();
  for (const raw of Array.isArray(j.objects) ? j.objects.slice(0, MAX_OBJECTS) : []) {
    const r = raw && typeof raw === 'object' ? (raw as Record<string, unknown>) : {};
    const o = makeObject(r);
    if (!o) continue;
    if (isUserId(r.id) && !seen.has(r.id)) o.id = r.id;
    seen.add(o.id); s.objects.push(o);
  }
  for (const id of Array.isArray(j.list) ? j.list.slice(0, MAX_LIST) : []) if ((isUserId(id) && seen.has(id)) || isKnownId(id)) s.list.push(id);
  if (j.labels && typeof j.labels === 'object') {
    for (const id of s.list) { const t = cleanText((j.labels as Record<string, unknown>)[id], MAX_NAME); if (t && !isUserId(id)) s.labels[id] = t; }
  }
  s.path = j.path !== false;
  return s;
}
export const saveText = (s: Store) => JSON.stringify({ objects: s.objects, list: s.list, labels: s.labels, path: s.path });
