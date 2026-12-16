import { StrictMode, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { SkyView, skyThemeFromSkyctl } from './SkyView';
import type { SkyPick } from '../pkg/sky-view';

function App() {
  const [night, setNight] = useState(false);
  const [picked, setPicked] = useState<SkyPick | null>(null);
  const theme = night ? 'night' : skyThemeFromSkyctl({ night: false, bg: '#0b1020', fg: '#c8d4ee', accent: '#ffb000', danger: '#ff5050', muted: '#3a4a70', phone: true });
  return (
    <div style={{ display: 'flex', flexDirection: 'column', height: '100dvh' }}>
      <div style={{ padding: 6 }}>
        <button onClick={() => setNight(!night)}>Night</button>{' '}
        <span data-testid="picked">{picked ? `${picked.id ?? 'sky'} ${picked.ra_deg.toFixed(3)} ${picked.dec_deg.toFixed(3)}` : 'nothing picked'}</span>{' '}
        <button disabled={!picked} onClick={() => alert(`Go to RA ${picked!.ra_deg} Dec ${picked!.dec_deg}`)}>Go to</button>
      </div>
      <div style={{ flex: 1 }}>
        <SkyView theme={theme} center={{ ra: 60, dec: 20, fov: 30 }} layers={{ grid_equatorial: true }} fovRect={{ w: 1, h: 0.6, rotation: 20 }} mount={{ ra: 60, dec: 20 }} selected={picked?.id ?? null} listLabel="Labelled stars in view" onTap={setPicked} />
      </div>
    </div>
  );
}
createRoot(document.getElementById('root')!).render(<StrictMode><App /></StrictMode>);
