// The thin React wrapper skyctl would own (about 40 lines): props in, events out, the theme mapped from skyctl's tokens.
import { useEffect, useRef } from 'react';
import '../pkg/sky-view.js';
import type { SkyBody, SkyLayers, SkyPick, SkyTheme, SkyViewChange, SkyViewElement } from '../pkg/sky-view';

export interface SkyViewProps {
  theme: string | SkyTheme;
  center: { ra: number; dec: number; fov: number };
  layers?: SkyLayers;
  fovRect?: { w: number; h: number; rotation: number };
  mount?: { ra: number; dec: number } | null;
  selected?: number | null;
  bodies?: SkyBody[];
  listLabel: string; // a translated string from the host: the component has no literal text
  onTap?: (p: SkyPick) => void;
  onLongPress?: (p: SkyPick) => void;
  onViewChange?: (v: SkyViewChange) => void;
}

export function SkyView(p: SkyViewProps) {
  const ref = useRef<SkyViewElement>(null);
  useEffect(() => {
    const el = ref.current! as unknown as EventTarget; // the d.ts overloads of addEventListener are not picked up by tsc here: open item
    const tap = ((e: CustomEvent<SkyPick>) => p.onTap?.(e.detail)) as EventListener, lp = ((e: CustomEvent<SkyPick>) => p.onLongPress?.(e.detail)) as EventListener, vc = ((e: CustomEvent<SkyViewChange>) => p.onViewChange?.(e.detail)) as EventListener;
    el.addEventListener('sky-tap', tap); el.addEventListener('sky-longpress', lp); el.addEventListener('sky-view', vc);
    return () => { el.removeEventListener('sky-tap', tap); el.removeEventListener('sky-longpress', lp); el.removeEventListener('sky-view', vc); };
  }, [p.onTap, p.onLongPress, p.onViewChange]);
  useEffect(() => { const el = ref.current!; el.theme = p.theme; }, [p.theme]);
  useEffect(() => { ref.current!.bodies = p.bodies ?? []; }, [p.bodies]);
  const a = (v: unknown) => (v === undefined || v === null ? undefined : String(v));
  // attributes are the declarative state: React sets them, the element applies them
  return <sky-view ref={ref as never} ra={a(p.center.ra)} dec={a(p.center.dec)} fov={a(p.center.fov)} layers={p.layers ? JSON.stringify(p.layers) : undefined}
    fov-rect={p.fovRect ? `${p.fovRect.w},${p.fovRect.h},${p.fovRect.rotation}` : undefined} mount={p.mount ? `${p.mount.ra},${p.mount.dec}` : undefined}
    selected={a(p.selected)} list-label={p.listLabel} style={{ display: 'block', width: '100%', height: '100%' }} />;
}

/** skyctl's theme tokens -> the sky theme (one function, the only place the two vocabularies meet). */
export function skyThemeFromSkyctl(t: { night: boolean; bg: string; fg: string; accent: string; danger: string; muted: string; phone: boolean }): SkyTheme {
  if (t.night) return 'night' as never; // the red-only built-in: never derived from tokens, so no stray blue can leak in
  return { extends: 'default', background: t.bg, label: t.fg, constellation_line: t.muted, grid: t.muted, fov: t.accent, crosshair: t.danger, density: t.phone ? 1.3 : 1.0 };
}

declare module 'react' { namespace JSX { interface IntrinsicElements { 'sky-view': Record<string, unknown> } } }
