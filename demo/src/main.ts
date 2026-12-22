// The skyview demo: plain TypeScript over the <sky-view> element. State goes in through attributes and properties, events
// come out; everything astronomical that is not drawing (time, sidereal time, altitude) is the HOST's job, so it is here.
import '../../examples/pkg/sky-view.js';
import * as LS_ from './lists';
import type { SkyLayerDef, SkyLayers, SkyInfo, SkyPackInfo, SkySearchHit, SkyViewElement } from '../../examples/pkg/sky-view';

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
const sky = $<SkyViewElement>('sky');
const RAD = Math.PI / 180;

const TYPES = ['Other', 'Galaxy', 'Group of galaxies', 'Globular cluster', 'Open cluster', 'Cluster with nebula', 'Planetary nebula', 'Emission nebula', 'Reflection nebula', 'Dark nebula', 'Nebula', 'Supernova remnant', 'Star or asterism', 'Nova'];
const THEMES: Record<string, string> = { dark: 'default', day: 'light', night: 'night', contrast: 'high-contrast' };
const PRESETS = [
  { name: 'Full frame + 200 mm lens', w: 36, h: 24, f: 200 },
  { name: '1-inch sensor (13.2 x 8.8 mm) + 400 mm', w: 13.2, h: 8.8, f: 400 },
  { name: 'ASI533 (11.3 x 11.3 mm) + 800 mm', w: 11.3, h: 11.3, f: 800 },
  { name: 'ASI585 (11.2 x 6.3 mm) + 2000 mm', w: 11.2, h: 6.3, f: 2000 },
  { name: 'Small sensor (5.6 x 3.2 mm) + 3000 mm', w: 5.6, h: 3.2, f: 3000 },
];

// ---- state of the host ----
const S = {
  selected: null as SkyInfo | null,
  mount: { ra: 83.8, dec: -5.4 },
  goto: null as { ra: number; dec: number } | null,
  tab: null as string | null,
  pack: null as SkyPackInfo | null,
  online: navigator.onLine,
  view: null as { ra_deg: number; dec_deg: number; fov_deg: number } | null,
};
sky.addEventListener('sky-view', (e) => { S.view = e.detail; });

// ---- formatting and astronomy that belongs to the host ----
const hms = (ra: number) => { const t = ((ra / 15) % 24 + 24) % 24, h = Math.floor(t), m = Math.floor((t - h) * 60), s = Math.round(((t - h) * 60 - m) * 60); return `${String(h).padStart(2, '0')}h ${String(m).padStart(2, '0')}m ${String(s).padStart(2, '0')}s`; };
const dms = (d: number) => { const a = Math.abs(d), g = Math.floor(a), m = Math.floor((a - g) * 60), s = Math.round(((a - g) * 60 - m) * 60); return `${d < 0 ? '-' : '+'}${String(g).padStart(2, '0')}° ${String(m).padStart(2, '0')}′ ${String(s).padStart(2, '0')}″`; };
const num = (id: string) => parseFloat($<HTMLInputElement>(id).value);
const timeMs = () => Date.parse($<HTMLInputElement>('s-time').value + ':00Z');
// the sidereal time is the component's (the same maths that turns the horizon): the demo only asks
const lstDeg = (ms: number, lon: number) => (customElements.get('sky-view') as unknown as typeof SkyViewElement).siderealDeg(ms, lon);
function altAz(ra: number, dec: number, lat: number, lst: number) {
  const H = (lst - ra) * RAD, d = dec * RAD, p = lat * RAD;
  const alt = Math.asin(Math.sin(d) * Math.sin(p) + Math.cos(d) * Math.cos(p) * Math.cos(H));
  const az = Math.atan2(-Math.cos(d) * Math.sin(H), Math.sin(d) * Math.cos(p) - Math.cos(d) * Math.sin(p) * Math.cos(H));
  return { alt: alt / RAD, az: ((az / RAD) % 360 + 360) % 360 };
}

// ---- site and time: the component owns the time (setTime, stepTime, now, sky-time); the page only shows it ----
let READY = false; // the wasm answers (the sidereal time) only once the element is ready
void sky.ready.then(() => { READY = true; });
const pad2 = (n: number) => String(n).padStart(2, '0');
const utcText = (ms: number) => { const d = new Date(ms); return `${d.getUTCFullYear()}-${pad2(d.getUTCMonth() + 1)}-${pad2(d.getUTCDate())} ${pad2(d.getUTCHours())}:${pad2(d.getUTCMinutes())}`; };
const localFmt = new Intl.DateTimeFormat(undefined, { year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', hourCycle: 'h23', timeZoneName: 'short' });
function showTime(d: { time_ms: number | null; live: boolean; lst_deg: number | null }) {
  const nowBtn = $<HTMLButtonElement>('s-now'), chip = $('time-chip');
  nowBtn.setAttribute('aria-pressed', String(d.live));
  if (d.time_ms === null) { chip.textContent = 'No time set'; return; }
  const iso = new Date(d.time_ms).toISOString();
  const input = $<HTMLInputElement>('s-time');
  if (document.activeElement !== input) input.value = iso.slice(0, 16);
  $('s-utc').textContent = `UTC    ${utcText(d.time_ms)}`;
  $('s-local').textContent = `Local  ${localFmt.format(new Date(d.time_ms)).replace(',', '')}`;
  chip.textContent = d.live ? 'Live: now' : `${utcText(d.time_ms)} UTC`;
  const lon = num('s-lon');
  const lst = d.lst_deg ?? (READY && Number.isFinite(lon) ? lstDeg(d.time_ms, lon) : null);
  if (lst !== null) $('s-lst').textContent = `${hms(lst)} (${lst.toFixed(2)}°)`;
  renderAltitude();
}
sky.addEventListener('sky-time', (e) => showTime(e.detail));
sky.addEventListener('sky-time', () => { const i = S.selected; if (i && (i.kind === 'satellite' || i.kind === 'comet' || i.kind === 'body' || i.kind === 'moon')) { S.selected = sky.info(i.id); renderCard(); } });
// The sky is level (ADR 0020): a place or a time that arrives after the view was set keeps the altitude and azimuth, so the opening look
// (the ra, dec and fov attributes, with the mount in the middle) is set again once the site is known.
function keepOpeningView() { const g = (a: string, d: number) => (sky.hasAttribute(a) ? Number(sky.getAttribute(a)) : d); sky.setView(g('ra', 60), g('dec', 20), g('fov', 60)); }
function applySite() {
  const lat = num('s-lat'), lon = num('s-lon'), t = timeMs();
  if (!Number.isFinite(lat) || !Number.isFinite(lon) || Math.abs(lat) > 90) return;
  sky.setPlace(lat, lon);
  // the time field shows whole minutes: a place typed while the clock runs, or a field that still shows the same minute, keeps the time as it is
  if (Number.isFinite(t) && (!sky.time || Math.floor(sky.time.getTime() / 60000) !== Math.floor(t / 60000))) sky.setTime(t);
  else if (sky.time) showTime({ time_ms: sky.time.getTime(), live: sky.live, lst_deg: null });
}
for (const b of Array.from(document.querySelectorAll<HTMLButtonElement>('[data-step]'))) b.onclick = () => sky.stepTime(Number(b.dataset.step));
$('s-now').onclick = () => { if (sky.live) sky.setTime(sky.time ?? new Date()); else sky.now(); };

// ---- the map's own controls: the Time strip (a slider around the time it opened at, Now, keys) and the Frame button ----
// The slider is a position on a short track; the component's maths (`scrubOffset`, `scrubPosition`) turns it into seconds from the anchor, the time the
// strip opened at (or the last time set from outside). The page only calls setTime and reads sky-time: the time itself stays the component's.
const SV_ = window.customElements.get('sky-view') as unknown as typeof SkyViewElement;
const tbar = $('timebar'), tslider = $<HTMLInputElement>('tb-slider'), topen = $<HTMLButtonElement>('time-open');
let tbAnchor = Date.now(), tbOwn = false; // tbOwn: the change comes from this strip, so the strip keeps its anchor
function offsetText(sec: number, live: boolean) {
  if (live) return 'Live: now';
  if (sec === 0) return 'At the time it opened';
  const a = Math.abs(sec), d = Math.floor(a / 86400), h = Math.floor((a % 86400) / 3600), m = Math.floor((a % 3600) / 60);
  return `${sec < 0 ? '-' : '+'}${[d ? `${d} d` : '', h ? `${h} h` : '', m || (!d && !h) ? `${m} min` : ''].filter(Boolean).join(' ')} from there`;
}
function showScrub(d: { time_ms: number | null; live: boolean }) {
  if (tbOwn) { return; }
  if (d.time_ms !== null) tbAnchor = d.time_ms; // the time was set from outside (or the clock ticks): the strip starts again from it
  tslider.value = '0';
  $('tb-offset').textContent = offsetText(0, d.live);
}
function setFromStrip(ms: number) {
  tbOwn = true;
  try { sky.setTime(ms); } finally { tbOwn = false; }
  const off = (sky.time?.getTime() ?? ms) - tbAnchor;
  tslider.value = String(Math.round(SV_.scrubPosition(off) * 1000));
  $('tb-offset').textContent = offsetText(off / 1000, false);
}
sky.addEventListener('sky-time', (e) => showScrub(e.detail));
tslider.addEventListener('input', () => { setFromStrip(tbAnchor + SV_.scrubOffset(+tslider.value / 1000) * 1000); });
function openStrip(on: boolean) {
  tbar.hidden = !on; topen.setAttribute('aria-expanded', String(on));
  if (on) { showScrub({ time_ms: sky.time?.getTime() ?? Date.now(), live: sky.live }); tslider.focus(); } else topen.focus();
}
topen.onclick = () => openStrip(!!tbar.hidden);
$('tb-close').onclick = () => openStrip(false);
$('tb-now').onclick = () => { sky.now(); };
// keys act only while the focus is inside the strip (they are listed on it)
tbar.addEventListener('keydown', (e) => {
  if (e.ctrlKey || e.metaKey || e.altKey) return;
  const base = (sky.time ?? new Date()).getTime();
  const step = (sec: number) => { e.preventDefault(); setFromStrip(base + sec * 1000); };
  if (e.key === 'ArrowLeft' || e.key === 'ArrowDown') step(e.shiftKey ? -3600 : -60);
  else if (e.key === 'ArrowRight' || e.key === 'ArrowUp') step(e.shiftKey ? 3600 : 60);
  else if (e.key === 'PageUp') step(86400);
  else if (e.key === 'PageDown') step(-86400);
  else if (e.key === 'n' || e.key === 'N') { e.preventDefault(); sky.now(); }
  else if (e.key === 'Escape') { e.preventDefault(); openStrip(false); }
});
const frameBtn = $<HTMLButtonElement>('frame-btn');
const showFrameState = () => frameBtn.setAttribute('aria-pressed', String(sky.frameVisible));
frameBtn.onclick = () => sky.showFrame();
sky.addEventListener('sky-frame', showFrameState);
void sky.ready.then(showFrameState);

// ---- the info card ----
function nameOf(i: SkyInfo) { return i.names.find((n) => n.startsWith('M ')) ?? i.names[0] ?? ''; }
// the pack's star ids: a Hipparcos number below 200,000, a Tycho-2 star from 600,000 (ids of synthetic stars: 200,000 and up)
const starDesignation = (id: number) => (id < 200000 ? `HIP ${id}` : id >= 600000 ? 'Tycho-2 star' : 'Star');
function renderCard() {
  const i = S.selected, facts = $('c-facts');
  facts.replaceChildren();
  $<HTMLAnchorElement>('c-astrobin').toggleAttribute('hidden', !i);
  for (const id of ['c-centre', 'c-mount', 'c-addlist']) $(id).toggleAttribute('disabled', !i);
  if (!i) { $('c-name').textContent = 'Nothing selected'; $('c-sub').textContent = 'Tap an object on the map or search for one.'; renderAstrobin(); renderAltitude(); return; }
  $('c-name').textContent = nameOf(i) || (i.kind === 'star' ? starDesignation(i.id) : 'Unnamed');
  $('c-sub').textContent = i.names.filter((n) => n !== nameOf(i)).slice(0, 4).join(' · ') || '';
  const add = (k: string, v: string) => { const dt = document.createElement('dt'), dd = document.createElement('dd'); dt.textContent = k; dd.textContent = v; facts.append(dt, dd); };
  add('Kind', i.kind === 'object' ? TYPES[i.type_code ?? 0] ?? 'Other' : i.kind === 'star' ? 'Star' : i.kind === 'satellite' ? 'Satellite' : i.kind === 'comet' ? 'Comet' : i.kind === 'moon' ? 'Moon of a planet' : i.kind === 'body' ? (i.body_kind === 'sun' ? 'Sun' : i.body_kind === 'moon' ? 'Moon' : 'Planet') : 'Constellation');
  if (i.mag != null && i.mag < 90) add(i.kind === 'comet' ? 'Magnitude (estimate)' : 'Magnitude', i.mag.toFixed(1));
  if (i.kind === 'satellite' || i.kind === 'comet') {
    add('Elements epoch', `${i.epoch ?? ''}${i.age_days != null ? ` (${Math.abs(i.age_days).toFixed(1)} days ${i.age_days < 0 ? 'ahead' : 'old'})` : ''}`);
    if (i.stale) add('Elements', 'Stale: more than 14 days from the time shown, the position may be far off');
  }
  if (i.kind === 'satellite') {
    if (i.alt_deg != null) add('Altitude, azimuth', `${i.alt_deg.toFixed(1)}°, ${(i.az_deg ?? 0).toFixed(1)}°${i.alt_deg < 0 ? ' (below the horizon)' : ''}`);
    if (i.range_km != null) add('Range', `${Math.round(i.range_km)} km`);
    if (i.sunlit != null) add('In sunlight', i.sunlit ? 'Yes' : 'No (in the Earth\'s shadow)');
    if (i.visible_pass != null) add('Visible pass', i.visible_pass ? 'Yes: above the horizon, lit, and the sky is dark' : 'No');
  }
  if (i.kind === 'comet' && i.r_au != null) add('Distance from the Sun, Earth', `${i.r_au.toFixed(2)} AU, ${(i.delta_au ?? 0).toFixed(2)} AU`);
  if (i.kind === 'moon' && i.separation_arcsec != null) {
    add('Planet', (i.planet ?? '').replace(/^./, (c) => c.toUpperCase()));
    add('From the planet', `${i.separation_arcsec.toFixed(1)}″ (${Math.abs(i.east_arcsec ?? 0).toFixed(1)}″ ${(i.east_arcsec ?? 0) < 0 ? 'west' : 'east'}, ${Math.abs(i.north_arcsec ?? 0).toFixed(1)}″ ${(i.north_arcsec ?? 0) < 0 ? 'south' : 'north'})`);
    add('Side', i.behind_planet_side ? 'Beyond the planet' : 'Nearer to us than the planet');
    if (i.eclipsed) add('In the planet\'s shadow', 'Yes (eclipsed)');
  }
  if (i.major_arcmin) add('Size', i.minor_arcmin && i.minor_arcmin !== i.major_arcmin ? `${i.major_arcmin.toFixed(1)}′ × ${i.minor_arcmin.toFixed(1)}′` : `${i.major_arcmin.toFixed(1)}′`);
  if (i.opacity) add('Opacity', `${i.opacity} of 6`);
  if (i.pa_deg != null) add('Position angle', `${i.pa_deg}°`);
  if (i.constellation) add('Constellation', i.constellation);
  add('RA (J2000)', hms(i.ra_deg));
  add('Dec (J2000)', dms(i.dec_deg));
  renderAstrobin(); renderAltitude();
}
// a plain link: no API, nothing sent by us; greyed with its reason while offline
function astrobinQuery(i: SkyInfo | null) { return i && i.names.length ? nameOf(i) : ''; }
function renderAstrobin() {
  const a = $<HTMLAnchorElement>('c-astrobin'), q = astrobinQuery(S.selected);
  if (q) a.href = `https://www.astrobin.com/search/?q=${encodeURIComponent(q)}`; else a.removeAttribute('href');
  const off = !S.online || !q;
  a.setAttribute('aria-disabled', String(off));
  a.tabIndex = off ? -1 : 0;
  const why = $('c-astrobin-why');
  why.hidden = !(S.selected && off);
  why.textContent = !S.online ? 'You are offline: AstroBin opens only with a connection.' : 'This star has no common name to search for.';
}
function renderAltitude() {
  const c = $<HTMLCanvasElement>('curve'), g = c.getContext('2d')!, i = S.selected, css = getComputedStyle(document.body);
  g.clearRect(0, 0, c.width, c.height);
  const lat = num('s-lat'), lon = num('s-lon'), t0 = sky.time?.getTime() ?? timeMs();
  $('c-altaz').textContent = '';
  if (!i || !Number.isFinite(t0)) return;
  const now = altAz(i.ra_deg, i.dec_deg, lat, lstDeg(t0, lon));
  $('c-altaz').textContent = `Altitude ${now.alt.toFixed(1)}°, azimuth ${now.az.toFixed(1)}° at the chosen time${now.alt < 0 ? ' (below the horizon)' : ''}`;
  const W = c.width, H = c.height, y = (a: number) => H - 14 - ((a + 20) / 110) * (H - 22);
  g.strokeStyle = css.getPropertyValue('--line'); g.fillStyle = css.getPropertyValue('--muted'); g.font = '11px sans-serif';
  g.beginPath(); g.moveTo(0, y(0)); g.lineTo(W, y(0)); g.stroke();
  g.fillText('horizon', 4, y(0) - 3);
  g.strokeStyle = css.getPropertyValue('--accent'); g.lineWidth = 2; g.beginPath();
  for (let k = 0; k <= 72; k++) {
    const a = altAz(i.ra_deg, i.dec_deg, lat, lstDeg(t0 + k * 600000, lon)).alt, x = (k / 72) * W;
    if (k === 0) g.moveTo(x, y(a)); else g.lineTo(x, y(a));
  }
  g.stroke();
  for (const h of [0, 3, 6, 9, 12]) g.fillText(`+${h}h`, (h / 12) * (W - 26), H - 2);
}

// ---- selection, search ----
function select(id: number | null) {
  S.selected = id == null ? null : sky.info(id);
  if (id != null && S.selected) sky.setAttribute('selected', String(id)); else sky.removeAttribute('selected');
  renderCard();
  if (S.selected) showTab('object');
}
function goTo(h: SkySearchHit) {
  const i = sky.info(h.id);
  const size = i?.major_arcmin ? i.major_arcmin / 60 : 0;
  sky.setView(h.ra_deg, h.dec_deg, Math.min(40, Math.max(2, size * 4 || 8)));
  select(h.id);
  closeResults();
}
const q = $<HTMLInputElement>('q'), list = $('results');
function closeResults() { list.hidden = true; q.setAttribute('aria-expanded', 'false'); }
function runSearch() {
  const hits = q.value.trim() ? sky.search(q.value, 12) : [];
  list.replaceChildren(...hits.map((h) => { const li = document.createElement('li'), b = document.createElement('button'), k = document.createElement('span'); b.type = 'button'; b.setAttribute('role', 'option'); b.dataset.id = String(h.id); b.textContent = h.label + (h.matched !== h.label ? ` (${h.matched})` : ''); k.className = 'k'; k.textContent = h.kind; b.append(k); b.onclick = () => goTo(h); li.append(b); return li; }));
  list.hidden = !hits.length; q.setAttribute('aria-expanded', String(hits.length > 0));
  if (q.value.trim() && !hits.length) { const li = document.createElement('li'); li.textContent = 'Nothing found'; li.style.padding = '10px 12px'; list.append(li); list.hidden = false; }
}
q.addEventListener('input', runSearch);
q.addEventListener('keydown', (e) => { if (e.key === 'Enter') { const h = sky.search(q.value, 1)[0]; if (h) goTo(h); } if (e.key === 'Escape') closeResults(); });
sky.addEventListener('sky-tap', (e) => { const d = e.detail; if (d.id != null) select(d.id); });

// ---- tabs ----
const TABS = ['object', 'lists', 'field', 'mount', 'site', 'display'], PANELS = [...TABS, 'credits', 'layers'];
// the map shrinks to the free area above the open panel, so what is selected is never hidden behind it
function updateDock() {
  const bar = document.querySelector('nav.tabs') as HTMLElement;
  document.documentElement.style.setProperty('--bar', `${bar.offsetHeight}px`);
  const p = S.tab ? $(`panel-${S.tab}`) : null;
  document.documentElement.style.setProperty('--dock', `calc(var(--bar) + var(--safe-b) + ${p ? p.offsetHeight : 0}px)`);
}
const dockSoon = () => requestAnimationFrame(updateDock);
new ResizeObserver(dockSoon).observe(document.body);
new ResizeObserver(dockSoon).observe(document.querySelector('nav.tabs')!);
function showTab(name: string | null) {
  S.tab = name;
  requestAnimationFrame(updateDock);
  for (const n of PANELS) {
    $(`panel-${n}`).hidden = n !== name;
    document.getElementById(`tab-${n}`)?.setAttribute('aria-selected', String(n === name));
  }
  layersBtn.setAttribute('aria-expanded', String(name === 'layers'));
  updateDock();
}
for (const n of PANELS) new ResizeObserver(dockSoon).observe($(`panel-${n}`));
for (const n of TABS) $(`tab-${n}`).onclick = () => showTab(S.tab === n ? null : n);

// ---- my objects and my list (kept in this browser's localStorage; the component keeps nothing) ----
const LIST_KEY = 'skyview-demo-lists';
let LST: LS_.Store = LS_.empty();
try { LST = LS_.loadStore(localStorage.getItem(LIST_KEY)); } catch { /* no storage: a list for this visit only */ }
let listNext: number | null = null;
function persist() { try { localStorage.setItem(LIST_KEY, LS_.saveText(LST)); } catch { /* private mode: nothing to remember */ } }
function labelOf(id: string) {
  const u = LST.objects.find((o) => o.id === id);
  if (u) return u.name;
  return LST.labels[id] ?? String(id).slice(String(id).indexOf(':') + 1);
}
function msg(id: string, text: string) { $(id).textContent = text; }
const ico = (d: string) => `<svg viewBox="0 0 20 20" width="18" height="18" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="${d}"/></svg>`;
const ICON = { up: ico('M5 12l5-5 5 5'), down: ico('M5 8l5 5 5-5'), x: ico('M6 6l8 8M14 6l-8 8') };
function applyLists() {
  sky.setUserObjects(LST.objects);
  sky.setList({ ids: LST.list, path: LST.path, next: LST.list.length ? Math.min(listNext ?? 0, LST.list.length - 1) : null });
  const ol = $('li-items');
  ol.replaceChildren(...LST.list.map((id, k) => {
    const li = document.createElement('li'), nm = document.createElement('span'), mk = (t: string, label: string, f: () => void, off = false) => { const b = document.createElement('button'); b.type = 'button'; if (t.startsWith('<svg')) b.innerHTML = t; else b.textContent = t; b.setAttribute('aria-label', `${label}: ${labelOf(id)}`); b.disabled = off; b.onclick = f; return b; };
    nm.className = 'nm'; nm.textContent = `${k + 1}. ${labelOf(id)}`; nm.title = labelOf(id);
    li.dataset.next = String(k === (listNext ?? 0)); li.dataset.id = id;
    nm.onclick = () => { if (sky.selectHostId(id)) { const p = sky.hostPosition(id); if (p) sky.setView(p[0], p[1], sky.getView().fov_deg); } };
    li.append(nm,
      mk('Next', 'Make next target', () => { listNext = k; applyLists(); }, k === (listNext ?? 0)),
      mk(ICON.up, 'Move up', () => { moveItem(k, -1); }, k === 0),
      mk(ICON.down, 'Move down', () => { moveItem(k, 1); }, k === LST.list.length - 1),
      mk(ICON.x, 'Remove', () => { LST.list.splice(k, 1); if (listNext != null && listNext >= LST.list.length) listNext = Math.max(0, LST.list.length - 1); persist(); applyLists(); }));
    return li;
  }));
  $('li-empty').hidden = LST.list.length > 0;
  $('li-count').textContent = LST.list.length ? `(${LST.list.length})` : '';
  $<HTMLInputElement>('li-path').checked = LST.path;
}
function moveItem(k: number, d: number) {
  const j = k + d; if (j < 0 || j >= LST.list.length) return;
  [LST.list[k], LST.list[j]] = [LST.list[j], LST.list[k]];
  if (listNext === k) listNext = j; else if (listNext === j) listNext = k;
  persist(); applyLists();
}
function hostIdOfSelected(): { id: string; label: string } | null {
  const i = S.selected; if (!i) return null;
  if (i.kind === 'star') return { id: `star:${i.id}`, label: nameOf(i) || starDesignation(i.id) };
  if (i.kind === 'body') return { id: `body:${nameOf(i)}`, label: nameOf(i) };
  if (i.kind !== 'object') return null;
  const u = LST.objects.find((o) => o.name === nameOf(i) && Math.abs(o.ra_deg - i.ra_deg) < 1e-6 && Math.abs(o.dec_deg - i.dec_deg) < 1e-6);
  if (u) return { id: u.id, label: u.name };
  return i.names[0] ? { id: `dso:${i.names[0]}`, label: nameOf(i) } : null;
}
$('c-addlist').onclick = () => {
  const h = hostIdOfSelected();
  if (!h || !(LS_.isUserId(h.id) || LS_.isKnownId(h.id))) { msg('li-msg', 'That object cannot be put on the list.'); showTab('lists'); return; }
  if (LST.list.includes(h.id)) { msg('li-msg', 'It is on the list already.'); showTab('lists'); return; }
  if (LST.list.length >= LS_.MAX_LIST) { msg('li-msg', 'The list is full.'); showTab('lists'); return; }
  LST.list.push(h.id); if (!LS_.isUserId(h.id)) LST.labels[h.id] = LS_.cleanText(h.label, LS_.MAX_NAME);
  persist(); applyLists(); msg('li-msg', `Added ${h.label}.`); showTab('lists');
};
$('li-path').onchange = () => { LST.path = $<HTMLInputElement>('li-path').checked; persist(); applyLists(); };
$('li-clear').onclick = () => { LST.list = []; listNext = null; persist(); applyLists(); msg('li-msg', 'The list is empty.'); };
$('li-export').onclick = () => {
  const url = URL.createObjectURL(new Blob([LS_.exportJson(LST)], { type: 'application/json' }));
  const a = document.createElement('a'); a.href = url; a.download = 'skyview-list.json'; document.body.append(a); a.click(); a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
  msg('li-msg', `Exported ${LST.objects.length} objects and ${LST.list.length} list entries.`);
};
const IMPORT_ERRORS: Record<string, string> = { too_big: 'That file is too big (1 MiB at most).', not_json: 'That file is not JSON.', not_ours: 'That is not a skyview list file.', version: 'That file is from another version of the format.', too_many: 'That file has too many entries.' };
async function importFile(f: File) {
  if (f.size > LS_.MAX_BYTES) { msg('li-msg', IMPORT_ERRORS.too_big); return; }
  const r = LS_.parseImport(await f.text());
  if (!r.ok) { msg('li-msg', IMPORT_ERRORS[r.error]); return; }
  const room = LS_.MAX_OBJECTS - LST.objects.length;
  if (r.objects.length > room) { msg('li-msg', IMPORT_ERRORS.too_many); return; }
  LST.objects.push(...r.objects);
  for (const id of r.list) if (!LST.list.includes(id) && LST.list.length < LS_.MAX_LIST) LST.list.push(id);
  Object.assign(LST.labels, r.labels); LST.path = r.path;
  persist(); applyLists();
  msg('li-msg', `Imported ${r.objects.length} objects and ${r.list.length} list entries${r.skipped ? `; ${r.skipped} could not be read and were left out` : ''}.`);
}
$<HTMLInputElement>('li-import').onchange = (e) => { const el = e.target as HTMLInputElement, f = el.files?.[0]; el.value = ''; if (f) void importFile(f); };

// the form: the same parser as a host's (the bare-number unit is the person's choice, never a guess)
function openForm(on: boolean) { $('ob-form').hidden = !on; $('ob-toggle').setAttribute('aria-expanded', String(on)); if (on) requestAnimationFrame(() => $<HTMLInputElement>('ob-name').focus({ preventScroll: false })); }
$('ob-toggle').onclick = () => openForm(!!$('ob-form').hidden);
const raKind = () => $<HTMLSelectElement>('ob-unit').value as 'ra_hours' | 'ra_deg';
$('ob-form').addEventListener('submit', async (e) => {
  e.preventDefault();
  const SV = window.customElements.get('sky-view') as unknown as typeof SkyViewElement;
  await SV.coordsReady();
  const ra = SV.parseCoord(raKind(), $<HTMLInputElement>('ob-ra').value);
  const dec = SV.parseCoord('dec', $<HTMLInputElement>('ob-dec').value);
  if (!ra.ok) { msg('ob-msg', `RA: ${ra.message}`); return; }
  if (!dec.ok) { msg('ob-msg', `Dec: ${dec.message}`); return; }
  if (LST.objects.length >= LS_.MAX_OBJECTS) { msg('ob-msg', 'There are too many objects.'); return; }
  const o = LS_.makeObject({ name: $<HTMLInputElement>('ob-name').value, ra_deg: ra.deg, dec_deg: dec.deg, note: $<HTMLInputElement>('ob-note').value });
  if (!o) { msg('ob-msg', 'Give the object a name.'); return; }
  LST.objects.push(o); LST.list.push(o.id); persist(); applyLists();
  for (const id of ['ob-name', 'ob-ra', 'ob-dec', 'ob-note']) $<HTMLInputElement>(id).value = '';
  msg('ob-msg', ''); msg('li-msg', `Added ${o.name}: on the map and at the end of the list.`); openForm(false);
  sky.setView(o.ra_deg, o.dec_deg, sky.getView().fov_deg);
});
let picking = false;
function setPicking(on: boolean) { picking = on; sky.setPickMode(on); $('ob-pick').setAttribute('aria-pressed', String(on)); $('ob-pick').textContent = on ? 'Tap the map...' : 'Pick on the map'; }
$('ob-pick').onclick = () => setPicking(!picking);
sky.addEventListener('sky-pick', (e) => {
  if (!picking) return;
  const d = e.detail; setPicking(false);
  $<HTMLInputElement>('ob-unit').value = 'ra_deg';
  $<HTMLInputElement>('ob-ra').value = d.ra_deg.toFixed(5); $<HTMLInputElement>('ob-dec').value = d.dec_deg.toFixed(5);
});
$('ob-centre').onclick = () => { const v = sky.getView(); $<HTMLInputElement>('ob-unit').value = 'ra_deg'; $<HTMLInputElement>('ob-ra').value = v.ra_deg.toFixed(5); $<HTMLInputElement>('ob-dec').value = v.dec_deg.toFixed(5); };

// ---- field of view ----
const fp = $<HTMLSelectElement>('f-preset');
fp.append(new Option('Custom', ''), ...PRESETS.map((p, k) => new Option(p.name, String(k))));
function applyField() {
  const w = num('f-w'), h = num('f-h'), r = num('f-rot');
  if (!(w > 0 && h > 0)) return;
  $('f-rot-out').textContent = String(r);
  sky.setAttribute('fov-rect', `${w},${h},${r}`);
}
fp.onchange = () => { const p = PRESETS[+fp.value]; if (!p) return; const deg = (s: number) => (2 * Math.atan(s / (2 * p.f)) / RAD).toFixed(3); $<HTMLInputElement>('f-w').value = deg(p.w); $<HTMLInputElement>('f-h').value = deg(p.h); applyField(); };
for (const id of ['f-w', 'f-h', 'f-rot']) $(id).addEventListener('input', () => { if (id !== 'f-rot') fp.value = ''; applyField(); });

// ---- mount ----
function setMount(ra: number, dec: number) {
  S.mount = { ra, dec };
  sky.setAttribute('mount', `${ra},${dec}`);
  $('m-pos').textContent = `RA ${hms(ra)}  Dec ${dms(dec)}`;
}
sky.addEventListener('sky-mount', (e) => { const { ra_deg, dec_deg } = e.detail; S.mount = { ra: ra_deg, dec: dec_deg }; $('m-pos').textContent = `RA ${hms(ra_deg)}  Dec ${dms(dec_deg)}`; });
$('m-goto').onclick = () => {
  const { ra, dec } = S.mount, o = $<HTMLOutputElement>('m-out');
  S.goto = { ra, dec };
  o.dataset.ra = ra.toFixed(5); o.dataset.dec = dec.toFixed(5);
  o.textContent = `Go to RA ${hms(ra)}  Dec ${dms(dec)}  (J2000: ${ra.toFixed(4)}°, ${dec.toFixed(4)}°). Shown only: no mount is connected.`;
};
$('c-mount').onclick = () => { if (S.selected) setMount(S.selected.ra_deg, S.selected.dec_deg); };
$('c-centre').onclick = () => { if (S.selected) sky.setView(S.selected.ra_deg, S.selected.dec_deg, sky.getView().fov_deg); };

// ---- site ----
for (const id of ['s-lat', 's-lon', 's-time']) $(id).addEventListener('input', applySite);

// ---- the place: typed, or "Use my location" (one ask, on a press; kept only if the person ticks the box) ----
const SITE_KEY = 'skyview-demo-site';
function saveSite() {
  try { if ($<HTMLInputElement>('s-remember').checked) localStorage.setItem(SITE_KEY, JSON.stringify({ lat: num('s-lat'), lon: num('s-lon') })); else localStorage.removeItem(SITE_KEY); } catch { /* nothing to remember */ }
}
try {
  const o = JSON.parse(localStorage.getItem(SITE_KEY) ?? 'null');
  if (o && Number.isFinite(o.lat) && Number.isFinite(o.lon) && Math.abs(o.lat) <= 90 && Math.abs(o.lon) <= 180) { $<HTMLInputElement>('s-lat').value = String(o.lat); $<HTMLInputElement>('s-lon').value = String(o.lon); $<HTMLInputElement>('s-remember').checked = true; }
} catch { /* a bad saved place is ignored */ }
for (const id of ['s-lat', 's-lon']) $(id).addEventListener('input', saveSite);
$('s-remember').onchange = saveSite;
const GEO_MANUAL = ' You can type your latitude and longitude above instead.';
$('s-geo').onclick = () => {
  const msgEl = $('s-geo-msg'), btn = $<HTMLButtonElement>('s-geo');
  if (!('geolocation' in navigator)) { msgEl.textContent = `This browser cannot tell where you are.${GEO_MANUAL}`; return; }
  if (!window.isSecureContext) { msgEl.textContent = `Your browser only gives a position to a secure page (https).${GEO_MANUAL}`; return; }
  btn.disabled = true; msgEl.textContent = 'Asking your browser for your position (it may ask you first)...';
  navigator.geolocation.getCurrentPosition((p) => {
    btn.disabled = false;
    const lat = Math.round(p.coords.latitude * 100) / 100, lon = Math.round(p.coords.longitude * 100) / 100;
    if (!(Math.abs(lat) <= 90 && Math.abs(lon) <= 180)) { msgEl.textContent = `The browser gave a position that makes no sense.${GEO_MANUAL}`; return; }
    $<HTMLInputElement>('s-lat').value = String(lat); $<HTMLInputElement>('s-lon').value = String(lon);
    applySite(); saveSite();
    msgEl.textContent = `Using ${lat}, ${lon} (rounded to about a kilometre). ${$<HTMLInputElement>('s-remember').checked ? 'Remembered in this browser.' : 'Not stored: it is gone when you close the page.'}`;
  }, (e) => {
    btn.disabled = false;
    msgEl.textContent = (e.code === 1 ? 'Your browser did not give the position (permission denied).' : e.code === 3 ? 'Finding your position took too long.' : 'Your position is not available now.') + GEO_MANUAL;
  }, { enableHighAccuracy: false, timeout: 10000, maximumAge: 0 });
};

// ---- layers ----
// The component keeps no state outside the page: THIS demo remembers the choice in localStorage; the component never stores anything.
const STORE = 'skyview-demo-layers';
const GROUPS: Record<string, string> = { sky: 'Sky', lines: 'Lines', overlays: 'Overlays' };
const LABELS: Record<string, string> = { landscape: 'Landscape', allsky: 'All-sky pictures', stars: 'Stars', star_labels: 'Star names', constellation_lines: 'Figures', constellation_names: 'Figure names', constellation_boundaries: 'Boundaries', deep_sky_objects: 'Deep-sky objects', deep_sky_labels: 'Deep-sky names', planets: 'Planets', planet_moons: 'Planet moons', satellites: 'Satellites', comets: 'Comets', milky_way: 'Milky Way', meridian: 'Meridian', equator: 'Celestial equator', ecliptic: 'Ecliptic', grid_equatorial: 'RA/Dec grid', grid_altaz: 'Alt-az grid', horizon: 'Horizon', horizon_fill: 'Ground', cardinals: 'N E S W', fov: 'Field of view', fov_compass: 'Field compass', mount_crosshair: 'Mount crosshair', selection: 'Selection ring' };
let defs: SkyLayerDef[] = [];
// The component's own defaults are a contract and stay as they are; THIS demo opens with a fuller sky: the ground, the local meridian and the RA/Dec grid on as well.
const DEMO_ON = ['landscape', 'meridian', 'grid_equatorial'];
const demoDefaults = (): Record<string, boolean> => ({ ...Object.fromEntries(defs.map((d) => [d.id, d.default])), ...Object.fromEntries(DEMO_ON.map((k) => [k, true])) });
function loadLayers(): SkyLayers {
  try { const o = JSON.parse(localStorage.getItem(STORE) ?? '{}'); return o && typeof o === 'object' ? o : {}; } catch { return {}; }
}
function saveLayers() { try { localStorage.setItem(STORE, JSON.stringify(sky.layers)); } catch { /* private mode: nothing to remember */ } }
function syncLayerUI() {
  const st = sky.layers as Record<string, boolean | number | null>;
  document.querySelectorAll<HTMLInputElement>('#l-groups input[data-layer]').forEach((c) => { c.checked = st[c.dataset.layer!] === true; });
  const auto = st.mag_limit == null;
  $<HTMLInputElement>('l-mag-auto').checked = auto;
  const r = $<HTMLInputElement>('l-mag'); r.disabled = auto; if (!auto) r.value = String(st.mag_limit);
  $('l-mag-out').textContent = auto ? 'auto' : `${st.mag_limit}`;
}
function setLayers(o: SkyLayers) { sky.layers = o; saveLayers(); syncLayerUI(); }
// the ground is always kept level (ADR 0020): there is no view mode to choose, so the demo has nothing to remember about it
function buildLayerUI() {
  defs = sky.layerDefs;
  const box = $('l-groups');
  box.replaceChildren(...Object.entries(GROUPS).map(([g, title]) => {
    const f = document.createElement('div'); f.className = 'group'; f.setAttribute('role', 'group'); f.setAttribute('aria-label', title); f.dataset.group = g;
    const h = document.createElement('h3'); h.textContent = title; f.append(h);
    for (const d of defs.filter((x) => x.group === g && !x.deprecated)) {
      const l = document.createElement('label'), c = document.createElement('input'), t = document.createElement('span');
      l.className = 'sw'; l.dataset.later = String(d.later); c.type = 'checkbox'; c.dataset.layer = d.id; c.disabled = d.later; c.setAttribute('aria-label', LABELS[d.id] ?? d.id);
      t.textContent = LABELS[d.id] ?? d.id; l.append(c, t);
      if (d.later) { const w = document.createElement('span'); w.className = 'why'; w.textContent = 'later'; l.append(w); l.title = d.doc; }
      c.onchange = () => setLayers({ [d.id]: c.checked });
      f.append(l);
    }
    return f;
  }));
  syncLayerUI();
}
// ---- the landscape: procedural, a bundled panorama, or the user's own picture (read in the browser, kept in memory only) ----
type Landscape = { id: string; name: string; attribution: string; spdx: string; url: string; license_file: string; file: string; vspan_deg: number; default_north_offset_deg: number };
const LS = { list: [] as Landscape[], choice: 'procedural', note: '', loaded: null as null | { w: number; h: number; vspan_deg: number } };
const MAX_W = 8192, MAX_H = 4096, MAX_BYTES = 20 * 1024 * 1024;
function lsNote(t: string) { LS.note = t; $('ls-note').textContent = t; }
function applyLandscape() {
  const o = { north_offset_deg: num('ls-north'), level_deg: num('ls-level'), opacity: num('ls-opacity') };
  sky.landscape = o;
  $('ls-north-out').textContent = String(o.north_offset_deg); $('ls-level-out').textContent = String(o.level_deg);
}
async function useBitmap(bmp: ImageBitmap, vspan: number, label: string) {
  await sky.setLandscapeImage(bmp, { vspanDeg: vspan });
  LS.loaded = { w: bmp.width, h: bmp.height, vspan_deg: vspan };
  bmp.close();
  lsNote(label);
}
async function chooseLandscape(id: string) {
  LS.choice = id; $<HTMLSelectElement>('ls-choice').value = id;
  $('ls-file-row').hidden = id !== 'own';
  if (id === 'procedural') { sky.clearLandscapeImage(); LS.loaded = null; lsNote('A soft ground under a gentle skyline. No picture.'); return; }
  if (id === 'own') { sky.clearLandscapeImage(); LS.loaded = null; lsNote('Pick a picture from your device. It is not uploaded: it stays in this page and is forgotten when you close it.'); return; }
  const l = LS.list.find((x) => x.id === id); if (!l) return;
  lsNote('Loading...');
  try {
    const r = await fetch(`landscapes/${l.file}`); if (!r.ok) throw new Error(String(r.status));
    const bmp = await createImageBitmap(await r.blob(), { premultiplyAlpha: 'none', colorSpaceConversion: 'none' });
    await useBitmap(bmp, l.vspan_deg, l.attribution);
    sky.landscape = { north_offset_deg: l.default_north_offset_deg }; $<HTMLInputElement>('ls-north').value = String(l.default_north_offset_deg); applyLandscape();
  } catch (e) { lsNote(`The picture could not be loaded: ${String(e)}`); }
}
/** the user's own picture: checked here, decoded here, never sent anywhere */
async function ownPicture(f: File) {
  if (f.size > MAX_BYTES) { lsNote(`That file is ${(f.size / 1048576).toFixed(1)} MB. The most this demo takes is 20 MB.`); return; }
  let bmp: ImageBitmap;
  try { bmp = await createImageBitmap(f, { premultiplyAlpha: 'none', colorSpaceConversion: 'none', imageOrientation: 'from-image' }); } catch { lsNote('That file is not a picture this browser can read.'); return; }
  if (bmp.width > MAX_W || bmp.height > MAX_H) { lsNote(`That picture is ${bmp.width} x ${bmp.height} pixels. The most this demo takes is ${MAX_W} wide and ${MAX_H} tall.`); bmp.close(); return; }
  if (bmp.height * 2 > bmp.width) { lsNote(`That picture is ${bmp.width} x ${bmp.height}: an equirectangular panorama is at most as tall as half its width.`); bmp.close(); return; }
  const vspan = Math.min(180, (360 * bmp.height) / bmp.width);
  try { await useBitmap(bmp, vspan, `Your picture (${bmp.width} x ${bmp.height}, ${vspan.toFixed(0)} degrees tall) stays on this device.`); } catch (e) { lsNote(`The picture could not be used: ${String(e)}`); }
}
$('ls-choice').onchange = () => { void chooseLandscape($<HTMLSelectElement>('ls-choice').value); };
$('ls-file').onchange = () => { const f = $<HTMLInputElement>('ls-file').files?.[0]; if (f) void ownPicture(f); };
for (const id of ['ls-north', 'ls-level', 'ls-opacity']) $(id).addEventListener('input', applyLandscape);
async function loadLandscapes() {
  try {
    const r = await fetch('landscapes/sources.json'); if (!r.ok) return;
    LS.list = (await r.json()).sources as Landscape[];
    const sel = $<HTMLSelectElement>('ls-choice');
    for (const l of LS.list) sel.append(new Option(l.name, l.id));
    sel.append(new Option('My own picture...', 'own'));
    $('cr-landscapes').replaceChildren(...LS.list.map((l) => { const li = document.createElement('li'), a = document.createElement('a'); const h = httpsOnly(l.url); if (h) a.href = h; a.target = '_blank'; a.rel = 'noopener noreferrer'; a.textContent = l.name; const t = document.createElement('a'); t.href = `landscapes/${l.license_file}`; t.target = '_blank'; t.rel = 'noopener noreferrer'; t.textContent = l.license_file; li.append(`${l.attribution} [${l.spdx}] `, a, ' ', t); return li; }));
  } catch { /* the demo works without them */ }
}
// The sky picture, one look (ADR 0016, addendum): the pack's Gaia map at a wide field, its dim sky darkened so it is not grey, which
// eases into the DSS2 colour tiles as the field narrows (between 40 and 15 degrees; their dim parts a little lifted on the way, so the
// two are close in brightness where they cross). The Gaia map alone where the colour pack is absent.
const FADE = { from: 40, to: 15 };
function skyLook() {
  sky.setSurveyLook(0, { gamma: 1.5, gain: 0.8, far: { gain: 1 }, from: 60, to: 25 });
  sky.setSurveyLook(1, { far: { opacity: 0, gamma: 0.72 }, ...FADE });
}
// The sky picture: the DSS2 colour pack (a separate folder, `colour/`, with its own licence and manifest; ADR 0016 addendum) where it
// is there, else the data pack's own Gaia tiles. Everything comes from this page's own server: no request goes anywhere else. The
// component's host survey (`addSurvey`) asks for one tile file at a time, only for what the screen shows.
interface ColourPack { format: string; tile_w: number; order_min: number; base_order: number; order_max: number; above_base: Record<string, number[]>; pack_base?: string }
function addColour(c: ColourPack) {
  const above = new Map(Object.entries(c.above_base).map(([o, l]) => [+o, new Set(l)]));
  sky.addSurvey({ id: 1, order_min: c.order_min, order_max: c.order_max, tile_w: c.tile_w }, async (order: number, npix: number) => {
    if (order > c.base_order && !above.get(order)?.has(npix)) return null;   // the pack has no such tile: the coarser one stays
    const r = await fetch(`colour/Norder${order}/Dir${Math.floor(npix / 10000) * 10000}/Npix${npix}.webp`);
    if (r.status === 404) return null;
    if (!r.ok) throw new Error(`colour tile: ${r.status}`);
    return r.blob();
  });
  $('cr-colour').hidden = false;
  document.body.dataset.sky = 'colour';
}
async function loadSky() {
  let colour: ColourPack | null = null;
  try { const r = await fetch('colour/manifest.json'); if (r.ok) colour = await r.json() as ColourPack; } catch { /* no colour pack */ }
  await sky.ready;
  if (colour?.format === 'skyview-colour-tiles') { addColour(colour); }
  skyLook();
  sky.setAttribute('pack-base', colour?.pack_base ?? 'pack/');
  sky.setAttribute('pack-deep', 'pack-deep/');
}
// what earlier versions of this page kept for the online pictures
try { localStorage.removeItem('skyview-demo-cds'); void window.caches?.delete('skyview-cds-tiles-v1'); } catch { /* nothing kept */ }
void loadSky();
sky.ready.then(() => { applyLists(); });
// ---- satellites and comets: the person's own element files, read in the browser, kept in memory only (nothing is fetched here) ----
const MV_MAX = { sat: 2 << 20, com: 1 << 20 };
async function loadElements(kind: 'sat' | 'com', f: File) {
  if (f.size > MV_MAX[kind]) { msg('mv-msg', `That file is too big (${MV_MAX[kind] >> 20} MiB at most).`); return; }
  try {
    const text = await f.text();
    if (kind === 'sat') {
      const r = sky.setSatellites(text);
      setLayers({ satellites: true });
      msg('mv-msg', `Loaded ${r.accepted} satellites${r.skipped_deep_space ? `; ${r.skipped_deep_space} deep-space orbits (period 225 minutes or more) are not supported and were left out` : ''}.`);
    } else {
      const r = sky.setComets(text);
      setLayers({ comets: true });
      msg('mv-msg', `Loaded ${r.accepted} comets${r.skipped_hyperbolic ? `; ${r.skipped_hyperbolic} hyperbolic orbits are not supported and were left out` : ''}.`);
    }
  } catch (e) { msg('mv-msg', `Not loaded: ${(e as Error)?.message ?? e}`); }
}
$<HTMLInputElement>('sat-file').onchange = (e) => { const el = e.target as HTMLInputElement, f = el.files?.[0]; el.value = ''; if (f) void loadElements('sat', f); };
$<HTMLInputElement>('com-file').onchange = (e) => { const el = e.target as HTMLInputElement, f = el.files?.[0]; el.value = ''; if (f) void loadElements('com', f); };
$<HTMLInputElement>('sat-all').onchange = () => { sky.showAllSatellites = $<HTMLInputElement>('sat-all').checked; };
$('l-all').onclick = () => setLayers(Object.fromEntries(defs.filter((d) => !d.later).map((d) => [d.id, true])));
$('l-defaults').onclick = () => setLayers({ ...demoDefaults(), mag_limit: null });
// A preset: the sky quiet, Jupiter and its four big moons (Io, Europa, Ganymede, Callisto) in the middle at 0.35 degrees across, at the time shown
$('l-jupiter').onclick = () => {
  const off = Object.fromEntries(defs.filter((d) => !d.later && d.id !== 'milky_way').map((d) => [d.id, false]));
  setLayers({ ...off, planets: true, planet_moons: true, selection: true, stars: true });
  const j = (sky.bodies ?? []).find((b) => b.name === 'Jupiter');
  if (j) sky.setView(j.ra_deg, j.dec_deg, 0.35);
};
$('l-mag-auto').onchange = () => setLayers({ mag_limit: $<HTMLInputElement>('l-mag-auto').checked ? null : num('l-mag') });
$('l-mag').addEventListener('input', () => setLayers({ mag_limit: num('l-mag') }));
const layersBtn = $('layers-open');
layersBtn.onclick = () => showTab(S.tab === 'layers' ? null : 'layers');
$('l-close').onclick = () => showTab(null);
document.addEventListener('keydown', (e) => { if (e.key === 'Escape' && (S.tab === 'layers' || S.tab === 'credits')) { showTab(null); layersBtn.focus(); } });

// ---- display ----
const themeSel = $<HTMLSelectElement>('d-theme');
function applyTheme() { document.body.dataset.theme = themeSel.value; sky.theme = THEMES[themeSel.value] ?? 'default'; renderAltitude(); }
themeSel.onchange = applyTheme;

// ---- the pack ----
sky.addEventListener('sky-pack', (e) => {
  S.pack = e.detail;
  const n = $('notice');
  n.hidden = !e.detail.synthetic;
  n.textContent = 'Demo stars are synthetic: not a real sky';
  renderCredits(e.detail);
  document.body.dataset.pack = 'ready';
});
// A link from a manifest is another person's text: only an https: address becomes a link (a `javascript:` or `data:` one would run or
// show what the manifest author chose); anything else is shown as plain text.
function httpsOnly(u: unknown): string { try { const x = new URL(String(u)); return x.protocol === 'https:' ? x.href : ''; } catch { return ''; } }
// credits: everything comes from the pack's manifest, so a swapped pack shows its own credits with no code change
function renderCredits(p: SkyPackInfo) {
  const nc = p.sources.filter((x) => x.non_commercial);
  const parts = [nc.some((x) => x.id.startsWith('esa-')) && 'Star data: ESA, CC BY-NC 3.0 IGO', nc.some((x) => x.id.startsWith('dss2')) && 'Pictures: DSS2 red, CC BY-NC-SA 4.0'].filter(Boolean);
  if (document.body.dataset.sky === 'colour') parts.push('Sky picture: Digitized Sky Survey - STScI/NASA, Colored & Healpixed by CDS');
  $('legal-text').textContent = nc.length || document.body.dataset.sky === 'colour' ? `Code: MIT. ${parts.join('. ')}: non-commercial use; see Credits` : 'Code: MIT. Data: own licences per file; see Credits';
  $('cr-notice').textContent = p.notice || 'The data files carry their own licences, listed below.';
  $('cr-sources').replaceChildren(...p.sources.map((x) => { const li = document.createElement('li'), a = document.createElement('a'); const h = httpsOnly(x.url); if (h) a.href = h; a.target = '_blank'; a.rel = 'noopener noreferrer'; a.textContent = x.name; li.append(`${x.attribution} [${x.spdx}${x.non_commercial ? ', non-commercial' : ''}] `, a); return li; }));
  const lic = p.files.filter((f) => f.role === 'license');
  $('cr-files').replaceChildren('Licence texts: ', ...lic.flatMap((f, k) => { const a = document.createElement('a'); a.href = `pack/${f.path}`; a.target = '_blank'; a.rel = 'noopener noreferrer'; a.textContent = f.path.replace('licenses/', ''); return k ? [', ', a] : [a]; }));
}
$('credits-open').onclick = () => showTab('credits');
$('d-credits').onclick = () => showTab('credits');
$('cr-close').onclick = () => showTab(null);
// the deep stars arrive when the field gets narrow (docs/deep-stars.md): the credits then list their sources too
sky.addEventListener('sky-deep', (e) => { S.pack = e.detail; renderCredits(e.detail); document.body.dataset.deep = 'ready'; });
sky.addEventListener('sky-deep-error', () => { document.body.dataset.deep = 'error'; });
sky.addEventListener('sky-pack-error', (e) => { $('notice').hidden = false; $('notice').textContent = `The sky data could not be loaded: ${e.detail.message}`; document.body.dataset.pack = 'error'; });

// ---- online state (the AstroBin link is the only thing that needs a connection) ----
const setOnline = () => { S.online = navigator.onLine; renderAstrobin(); };
addEventListener('online', setOnline); addEventListener('offline', setOnline);

// ---- start ----
applyTheme(); applyField(); applySite(); setMount(S.mount.ra, S.mount.dec); renderCard();
void loadLandscapes();
sky.ready.then(() => { defs = sky.layerDefs; sky.layers = { ...demoDefaults(), ...loadLayers() }; buildLayerUI(); applySite(); keepOpeningView(); });

// the state export tests read: what the host knows, not pixels
(window as unknown as { demoState: () => unknown }).demoState = () => ({
  selected: S.selected && { id: S.selected.id, name: nameOf(S.selected), kind: S.selected.kind, ra: S.selected.ra_deg, dec: S.selected.dec_deg },
  mount: S.mount, goto: S.goto, tab: S.tab, theme: themeSel.value, online: S.online,
  fov: sky.getView().fov_deg, view: sky.getView(), pack: S.pack && { synthetic: S.pack.synthetic, stars: S.pack.stars, objects: S.pack.objects, constellations: S.pack.constellations },
  site: { lat: num('s-lat'), lon: num('s-lon'), time: $<HTMLInputElement>('s-time').value },
  layers: sky.layers,
  viewMode: { mode: sky.viewMode },
  landscape: { choice: LS.choice, note: LS.note, loaded: LS.loaded, ...sky.landscape },
  sky: sky.getState(),
  lists: { objects: LST.objects.map((o) => ({ id: o.id, name: o.name, ra_deg: o.ra_deg, dec_deg: o.dec_deg })), list: LST.list.slice(), next: listNext ?? 0, path: LST.path },
});
