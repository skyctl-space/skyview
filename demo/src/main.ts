// The skyview demo: plain TypeScript over the <sky-view> element. State goes in through attributes and properties, events
// come out; everything astronomical that is not drawing (time, sidereal time, altitude) is the HOST's job, so it is here.
import '../../examples/pkg/sky-view.js';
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
const lstDeg = (ms: number, lon: number) => { const T = ms / 86400000 + 2440587.5 - 2451545.0; return (((280.46061837 + 360.98564736629 * T + lon) % 360) + 360) % 360; };
function altAz(ra: number, dec: number, lat: number, lst: number) {
  const H = (lst - ra) * RAD, d = dec * RAD, p = lat * RAD;
  const alt = Math.asin(Math.sin(d) * Math.sin(p) + Math.cos(d) * Math.cos(p) * Math.cos(H));
  const az = Math.atan2(-Math.cos(d) * Math.sin(H), Math.sin(d) * Math.cos(p) - Math.cos(d) * Math.sin(p) * Math.cos(H));
  return { alt: alt / RAD, az: ((az / RAD) % 360 + 360) % 360 };
}

// ---- site and time ----
function applySite() {
  const lat = num('s-lat'), lon = num('s-lon'), t = timeMs();
  if (!Number.isFinite(lat) || !Number.isFinite(lon) || !Number.isFinite(t)) return;
  const lst = lstDeg(t, lon);
  sky.setSite(lat, lst);
  $('s-lst').textContent = `${hms(lst)} (${lst.toFixed(2)}°)`;
  renderAltitude();
}

// ---- the info card ----
function nameOf(i: SkyInfo) { return i.names.find((n) => n.startsWith('M ')) ?? i.names[0] ?? ''; }
// the pack's star ids: a Hipparcos number below 200,000, a Tycho-2 star from 600,000 (ids of synthetic stars: 200,000 and up)
const starDesignation = (id: number) => (id < 200000 ? `HIP ${id}` : id >= 600000 ? 'Tycho-2 star' : 'Star');
function renderCard() {
  const i = S.selected, facts = $('c-facts');
  facts.replaceChildren();
  $<HTMLAnchorElement>('c-astrobin').toggleAttribute('hidden', !i);
  for (const id of ['c-centre', 'c-mount']) $(id).toggleAttribute('disabled', !i);
  if (!i) { $('c-name').textContent = 'Nothing selected'; $('c-sub').textContent = 'Tap an object on the map or search for one.'; renderAstrobin(); renderAltitude(); return; }
  $('c-name').textContent = nameOf(i) || (i.kind === 'star' ? starDesignation(i.id) : 'Unnamed');
  $('c-sub').textContent = i.names.filter((n) => n !== nameOf(i)).slice(0, 4).join(' · ') || '';
  const add = (k: string, v: string) => { const dt = document.createElement('dt'), dd = document.createElement('dd'); dt.textContent = k; dd.textContent = v; facts.append(dt, dd); };
  add('Kind', i.kind === 'object' ? TYPES[i.type_code ?? 0] ?? 'Other' : i.kind === 'star' ? 'Star' : 'Constellation');
  if (i.mag != null && i.mag < 90) add('Magnitude', i.mag.toFixed(1));
  if (i.major_arcmin) add('Size', i.minor_arcmin && i.minor_arcmin !== i.major_arcmin ? `${i.major_arcmin.toFixed(1)}′ × ${i.minor_arcmin.toFixed(1)}′` : `${i.major_arcmin.toFixed(1)}′`);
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
  const lat = num('s-lat'), lon = num('s-lon'), t0 = timeMs();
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
const TABS = ['object', 'field', 'mount', 'site', 'display'], PANELS = [...TABS, 'credits', 'layers'];
// the map shrinks to the free area above the open panel, so what is selected is never hidden behind it
function updateDock() {
  const bar = document.querySelector('nav.tabs') as HTMLElement;
  document.documentElement.style.setProperty('--bar', `${bar.offsetHeight}px`);
  const p = S.tab ? $(`panel-${S.tab}`) : null;
  document.documentElement.style.setProperty('--dock', `calc(var(--bar) + var(--safe-b) + ${p ? p.offsetHeight : 0}px)`);
}
new ResizeObserver(updateDock).observe(document.body);
new ResizeObserver(updateDock).observe(document.querySelector('nav.tabs')!);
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
for (const n of PANELS) new ResizeObserver(updateDock).observe($(`panel-${n}`));
for (const n of TABS) $(`tab-${n}`).onclick = () => showTab(S.tab === n ? null : n);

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
$('s-now').onclick = () => { $<HTMLInputElement>('s-time').value = new Date().toISOString().slice(0, 16); applySite(); };

// ---- layers ----
// The component keeps no state outside the page: THIS demo remembers the choice in localStorage; the component never stores anything.
const STORE = 'skyview-demo-layers';
const GROUPS: Record<string, string> = { sky: 'Sky', lines: 'Lines', overlays: 'Overlays' };
const LABELS: Record<string, string> = { landscape: 'Landscape', allsky: 'All-sky pictures', stars: 'Stars', star_labels: 'Star names', constellation_lines: 'Figures', constellation_names: 'Figure names', constellation_boundaries: 'Boundaries', deep_sky_objects: 'Deep-sky objects', deep_sky_labels: 'Deep-sky names', planets: 'Planets', satellites: 'Satellites', comets: 'Comets', milky_way: 'Milky Way', meridian: 'Meridian', equator: 'Celestial equator', ecliptic: 'Ecliptic', grid_equatorial: 'RA/Dec grid', grid_altaz: 'Alt-az grid', horizon: 'Horizon', horizon_fill: 'Ground', cardinals: 'N E S W', fov: 'Field of view', fov_compass: 'Field compass', mount_crosshair: 'Mount crosshair', selection: 'Selection ring' };
let defs: SkyLayerDef[] = [];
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
function setLayers(o: SkyLayers) { sky.layers = o; saveLayers(); syncLayerUI(); applyViewMode(); }
// ---- the view: with the landscape on the ground stays level (horizon view); "sky-fixed" is the chart, north up. Remembered by the demo only ----
const VIEW_KEY = 'skyview-demo-view';
const VIEW = { skyFixed: (() => { try { return JSON.parse(localStorage.getItem(VIEW_KEY) ?? '{}').skyFixed === true; } catch { return false; } })() };
function applyViewMode() {
  const want = !VIEW.skyFixed && sky.layers.landscape ? 'horizon' : 'sky';
  if (sky.viewMode !== want) sky.viewMode = want;
  $<HTMLInputElement>('v-skyfixed').checked = VIEW.skyFixed;
  $('v-note').textContent = want === 'horizon' ? 'Horizon view: the ground stays level; drag to turn and tilt.' : VIEW.skyFixed ? 'Sky-fixed: north is up.' : 'Sky-fixed: north is up (the landscape layer is off).';
}
$('v-skyfixed').onchange = () => { VIEW.skyFixed = $<HTMLInputElement>('v-skyfixed').checked; try { localStorage.setItem(VIEW_KEY, JSON.stringify(VIEW)); } catch { /* nothing to remember */ } applyViewMode(); };
function buildLayerUI() {
  defs = sky.layerDefs;
  const box = $('l-groups');
  box.replaceChildren(...Object.entries(GROUPS).map(([g, title]) => {
    const f = document.createElement('div'); f.className = 'group'; f.setAttribute('role', 'group'); f.setAttribute('aria-label', title); f.dataset.group = g;
    const h = document.createElement('h3'); h.textContent = title; f.append(h);
    for (const d of defs.filter((x) => x.group === g && x.id !== 'imagery')) {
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
    $('cr-landscapes').replaceChildren(...LS.list.map((l) => { const li = document.createElement('li'), a = document.createElement('a'); a.href = l.url; a.target = '_blank'; a.rel = 'noopener noreferrer'; a.textContent = l.name; const t = document.createElement('a'); t.href = `landscapes/${l.license_file}`; t.target = '_blank'; t.rel = 'noopener noreferrer'; t.textContent = l.license_file; li.append(`${l.attribution} [${l.spdx}] `, a, ' ', t); return li; }));
  } catch { /* the demo works without them */ }
}
// finer pictures from the CDS, fetched by THIS page (the component never fetches): ON by default, with an off switch, remembered on this
// device only. Direct from the CDS (alasky.cds.unistra.fr), politely: the browser names itself (no personal detail is sent: no referrer,
// no credentials), at most 6 requests in flight (the element's cap) and one new request every 40 ms, only the tiles the screen shows,
// no tile twice (a Cache API cache of at most 1500 tiles, about 60 MB), a coarser tile under a finer one while it loads. Automated test
// browsers (navigator.webdriver) start with it off, so a test run never asks the CDS.
const CDS_KEY = 'skyview-demo-cds', CDS_BASE = 'https://alasky.cds.unistra.fr/DSS/DSSColor', CDS_CACHE = 'skyview-cds-tiles-v1', CDS_MAX = 1500;
let cdsGate = 0;
async function cdsPoliteWait() {
  const now = performance.now(), at = Math.max(now, cdsGate);
  cdsGate = at + 40;
  if (at > now) await new Promise((r) => setTimeout(r, at - now));
}
async function cdsTile(order: number, npix: number): Promise<Blob | null> {
  const url = `${CDS_BASE}/Norder${order}/Dir${Math.floor(npix / 10000) * 10000}/Npix${npix}.jpg`;
  const cache = 'caches' in window ? await caches.open(CDS_CACHE).catch(() => null) : null;
  const hit = await cache?.match(url);
  if (hit) return hit.blob();
  await cdsPoliteWait();
  const r = await fetch(url, { referrerPolicy: 'no-referrer', credentials: 'omit' });
  if (r.status === 404) return null;
  if (!r.ok) throw new Error(`CDS ${r.status}`);
  if (cache) {
    await cache.put(url, r.clone()).catch(() => { /* a full disk: no cache, the tile still shows */ });
    const keys = await cache.keys();
    for (const k of keys.slice(0, Math.max(0, keys.length - CDS_MAX))) await cache.delete(k);
  }
  return r.blob();
}
function applyCds() {
  const on = $<HTMLInputElement>('a-cds').checked;
  try { localStorage.setItem(CDS_KEY, on ? '1' : '0'); } catch { /* nothing to remember */ }
  if (on) sky.addSurvey({ id: 1, order_min: 5, order_max: 9, tile_w: 512 }, cdsTile); else sky.removeSurvey(1);
  $('cr-cds').hidden = false;
}
try { const v = localStorage.getItem(CDS_KEY); $<HTMLInputElement>('a-cds').checked = v === null ? !navigator.webdriver : v === '1'; } catch { $<HTMLInputElement>('a-cds').checked = !navigator.webdriver; }
$('a-cds').onchange = applyCds;
sky.ready.then(() => { if ($<HTMLInputElement>('a-cds').checked) applyCds(); });
$('l-all').onclick = () => setLayers(Object.fromEntries(defs.filter((d) => !d.later).map((d) => [d.id, true])));
$('l-defaults').onclick = () => setLayers({ ...Object.fromEntries(defs.map((d) => [d.id, d.default])), mag_limit: null });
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
// credits: everything comes from the pack's manifest, so a swapped pack shows its own credits with no code change
function renderCredits(p: SkyPackInfo) {
  const nc = p.sources.filter((x) => x.non_commercial);
  const parts = [nc.some((x) => x.id.startsWith('esa-')) && 'Star data: ESA, CC BY-NC 3.0 IGO', nc.some((x) => x.id.startsWith('dss2')) && 'Pictures: DSS2 red, CC BY-NC-SA 4.0'].filter(Boolean);
  $('legal-text').textContent = nc.length ? `Code: MIT. ${parts.join('. ')}: non-commercial use; see Credits` : 'Code: MIT. Data: own licences per file; see Credits';
  $('cr-notice').textContent = p.notice || 'The data files carry their own licences, listed below.';
  $('cr-sources').replaceChildren(...p.sources.map((x) => { const li = document.createElement('li'), a = document.createElement('a'); a.href = x.url; a.target = '_blank'; a.rel = 'noopener noreferrer'; a.textContent = x.name; li.append(`${x.attribution} [${x.spdx}${x.non_commercial ? ', non-commercial' : ''}] `, a); return li; }));
  const lic = p.files.filter((f) => f.role === 'license');
  $('cr-files').replaceChildren('Licence texts: ', ...lic.flatMap((f, k) => { const a = document.createElement('a'); a.href = `pack/${f.path}`; a.target = '_blank'; a.rel = 'noopener noreferrer'; a.textContent = f.path.replace('licenses/', ''); return k ? [', ', a] : [a]; }));
}
$('credits-open').onclick = () => showTab('credits');
$('d-credits').onclick = () => showTab('credits');
$('cr-close').onclick = () => showTab(null);
sky.addEventListener('sky-pack-error', (e) => { $('notice').hidden = false; $('notice').textContent = `The sky data could not be loaded: ${e.detail.message}`; document.body.dataset.pack = 'error'; });

// ---- online state (the AstroBin link is the only thing that needs a connection) ----
const setOnline = () => { S.online = navigator.onLine; renderAstrobin(); };
addEventListener('online', setOnline); addEventListener('offline', setOnline);

// ---- start ----
applyTheme(); applyField(); applySite(); setMount(S.mount.ra, S.mount.dec); renderCard();
void loadLandscapes();
sky.ready.then(() => { sky.layers = { ...Object.fromEntries(sky.layerDefs.map((d) => [d.id, d.default])), horizon_fill: false, ...loadLayers() }; buildLayerUI(); applySite(); applyViewMode(); });

// the state export tests read: what the host knows, not pixels
(window as unknown as { demoState: () => unknown }).demoState = () => ({
  selected: S.selected && { id: S.selected.id, name: nameOf(S.selected), kind: S.selected.kind, ra: S.selected.ra_deg, dec: S.selected.dec_deg },
  mount: S.mount, goto: S.goto, tab: S.tab, theme: themeSel.value, online: S.online,
  fov: sky.getView().fov_deg, view: sky.getView(), pack: S.pack && { synthetic: S.pack.synthetic, stars: S.pack.stars, objects: S.pack.objects, constellations: S.pack.constellations },
  site: { lat: num('s-lat'), lon: num('s-lon'), time: $<HTMLInputElement>('s-time').value },
  layers: sky.layers,
  viewMode: { mode: sky.viewMode, skyFixed: VIEW.skyFixed },
  landscape: { choice: LS.choice, note: LS.note, loaded: LS.loaded, ...sky.landscape },
  imagery: sky.imagery,
  images: sky.images,
  sky: sky.getState(),
});
