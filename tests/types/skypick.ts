// Type-level test (run by scripts/package-demo.sh with tsc --noEmit): SkyPick and SkyPickPoint are two different shapes, not one merged interface.
import type { SkyPick, SkyPickPoint, SkyViewElement } from '../../crates/skyview-wasm/js/sky-view';

declare const el: SkyViewElement;
el.addEventListener('sky-tap', (e) => {
  const p: SkyPick = e.detail;
  const id: number | null = p.id;
  const host: string | null = p.host_id;
  const body: boolean = p.is_body;
  void [id, host, body, p.dist_px];
  // @ts-expect-error a tap has no date coordinates (those are the pick-mode point's)
  void p.ra_date_deg;
});
el.addEventListener('sky-pick', (e) => {
  const p: SkyPickPoint = e.detail;
  void [p.ra_deg, p.dec_deg, p.ra_date_deg, p.dec_date_deg, p.x, p.y];
  // @ts-expect-error a picked point is not an object: no id
  void p.id;
});
