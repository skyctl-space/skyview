// Shared by index.html: add device facts, show a short summary that fits one phone screen (a screenshot works),
// POST the results to the page's own origin (/results, served by scripts/serve.py) and show a big status.
export function glRenderer() {
  try {
    const gl = document.createElement('canvas').getContext('webgl2') || document.createElement('canvas').getContext('webgl');
    if (!gl) return 'no webgl';
    const ext = gl.getExtension('WEBGL_debug_renderer_info');
    return ext ? gl.getParameter(ext.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER);
  } catch (e) { return 'error: ' + e; }
}

export function addDeviceFacts(results) {
  results.webgl_renderer = glRenderer();
  results.screen = `${screen.width}x${screen.height}`;
  results.window = `${innerWidth}x${innerHeight}`;
  results.dpr = devicePixelRatio;
  results.sent_from = location.origin;
}

export function summary(r) {
  const row = (n, k) => (r[k] ? `${n}: ${r[k].fps_mean} fps, gap p95 ${r[k].frame_gap_ms_p95} ms, cpu ${r[k].render_cpu_ms_mean} ms, ${r[k].mean_stars_drawn} stars` : `${n}: -`);
  return [r.candidate, `first frame ${r.time_to_first_frame_ms ?? '-'} ms, wasm load ${r.wasm_load_ms ?? '-'} ms`, row('typical', 'typical_auto_magnitude_limit'), row('stress', 'stress_all_20000_stars_wide'), `GPU: ${r.webgl_renderer}`, `screen ${r.screen} @${r.dpr}x`].join('\n');
}

export async function sendResults(results, statusEl, outEl, jsonEl) {
  addDeviceFacts(results);
  outEl.textContent = summary(results);
  jsonEl.value = JSON.stringify(results, null, 1); // the old fallback: the full JSON to select by hand
  statusEl.className = 'status';
  statusEl.textContent = 'Sending...';
  try {
    const r = await fetch('/results', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(results) });
    if (!r.ok) throw new Error(`${r.status} ${await r.text()}`);
    statusEl.textContent = 'Sent to the Mac';
    statusEl.className = 'status ok';
    window.__sent = true;
  } catch (e) {
    statusEl.textContent = `Not sent: ${e.message || e}`;
    statusEl.className = 'status bad';
    window.__sent = false;
  }
}
