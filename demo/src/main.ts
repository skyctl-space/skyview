// The skyview demo: plain TypeScript over the <sky-view> element. State goes in through attributes and properties, events
// come out; everything astronomical that is not drawing (time, sidereal time, altitude) is the HOST's job, so it is here.
import '../../examples/pkg/sky-view.js';
import type { SkyInfo, SkyPackInfo, SkySearchHit, SkyViewElement } from '../../examples/pkg/sky-view';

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
const LAYERS: [string, string, boolean][] = [['stars', 'Stars', true], ['constellations', 'Figures', true], ['boundaries', 'Boundaries', false], ['objects', 'Deep-sky objects', true], ['labels', 'Labels', true], ['grid', 'Grid', false], ['horizon', 'Horizon', true]];

// ---- state of the host ----
const S = {
  selected: null as SkyInfo | null,
  mount: { ra: 83.8, dec: -5.4 },
  goto: null as { ra: number; dec: number } | null,
  tab: null as string | null,
  pack: null as SkyPackInfo | null,
  online: navigator.onLine,
};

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
function renderCard() {
  const i = S.selected, facts = $('c-facts');
  facts.replaceChildren();
  $<HTMLAnchorElement>('c-astrobin').toggleAttribute('hidden', !i);
  for (const id of ['c-centre', 'c-mount']) $(id).toggleAttribute('disabled', !i);
  if (!i) { $('c-name').textContent = 'Nothing selected'; $('c-sub').textContent = 'Tap an object on the map or search for one.'; renderAstrobin(); renderAltitude(); return; }
  $('c-name').textContent = nameOf(i) || (i.kind === 'star' ? 'Star (synthetic placeholder)' : 'Unnamed');
  $('c-sub').textContent = i.names.filter((n) => n !== nameOf(i)).slice(0, 4).join(' · ') || (i.kind === 'star' && !i.names.length ? 'This star belongs to the synthetic demo field' : '');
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
  why.textContent = !S.online ? 'You are offline: AstroBin opens only with a connection.' : 'This synthetic star has no name to search for.';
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
function showTab(name: string | null) {
  S.tab = name;
  for (const n of ['object', 'field', 'mount', 'site', 'display']) {
    $(`panel-${n}`).hidden = n !== name;
    $(`tab-${n}`).setAttribute('aria-selected', String(n === name));
  }
}
for (const n of ['object', 'field', 'mount', 'site', 'display']) $(`tab-${n}`).onclick = () => showTab(S.tab === n ? null : n);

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
$('c-centre').onclick = () => { if (S.selected) sky.setView(S.selected.ra_deg, S.selected.dec_deg, sky.fovDeg); };

// ---- site ----
for (const id of ['s-lat', 's-lon', 's-time']) $(id).addEventListener('input', applySite);
$('s-now').onclick = () => { $<HTMLInputElement>('s-time').value = new Date().toISOString().slice(0, 16); applySite(); };

// ---- display ----
const layerBox = document.getElementById('d-layers')!;
for (const [k, label, on] of LAYERS) { const l = document.createElement('label'), c = document.createElement('input'); c.type = 'checkbox'; c.checked = on; c.dataset.layer = k; c.onchange = applyLayers; l.append(c, label); layerBox.append(l); }
function applyLayers() { const o: Record<string, boolean> = {}; layerBox.querySelectorAll<HTMLInputElement>('input').forEach((c) => { o[c.dataset.layer!] = c.checked; }); sky.setAttribute('layers', JSON.stringify(o)); }
const themeSel = $<HTMLSelectElement>('d-theme');
function applyTheme() { document.body.dataset.theme = themeSel.value; sky.theme = THEMES[themeSel.value] ?? 'default'; renderAltitude(); }
themeSel.onchange = applyTheme;

// ---- the pack ----
sky.addEventListener('sky-pack', (e) => {
  S.pack = e.detail;
  const n = $('notice');
  n.hidden = !e.detail.synthetic;
  n.textContent = 'Demo stars are synthetic: not a real sky';
  n.title = e.detail.notice;
  $('d-sources').textContent = e.detail.sources.map((s) => `${s.name} (${s.spdx})`).join('; ');
  document.body.dataset.pack = 'ready';
});
sky.addEventListener('sky-pack-error', (e) => { $('notice').hidden = false; $('notice').textContent = `The sky data could not be loaded: ${e.detail.message}`; document.body.dataset.pack = 'error'; });

// ---- online state (the AstroBin link is the only thing that needs a connection) ----
const setOnline = () => { S.online = navigator.onLine; renderAstrobin(); };
addEventListener('online', setOnline); addEventListener('offline', setOnline);

// ---- start ----
applyTheme(); applyLayers(); applyField(); applySite(); setMount(S.mount.ra, S.mount.dec); renderCard();
sky.ready.then(() => { applySite(); });

// the state export tests read: what the host knows, not pixels
(window as unknown as { demoState: () => unknown }).demoState = () => ({
  selected: S.selected && { id: S.selected.id, name: nameOf(S.selected), kind: S.selected.kind, ra: S.selected.ra_deg, dec: S.selected.dec_deg },
  mount: S.mount, goto: S.goto, tab: S.tab, theme: themeSel.value, online: S.online,
  fov: sky.fovDeg, pack: S.pack && { synthetic: S.pack.synthetic, stars: S.pack.stars, objects: S.pack.objects, constellations: S.pack.constellations },
  site: { lat: num('s-lat'), lon: num('s-lon'), time: $<HTMLInputElement>('s-time').value },
  sky: sky.getState(),
});
