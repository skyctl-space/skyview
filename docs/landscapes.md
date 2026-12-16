# Landscapes

The `landscape` layer draws the ground and the skyline around the horizon. By default it is **procedural**: a soft ground under a gentle skyline, in the theme's colours, with no picture and no licence. A host can also give it an **equirectangular panorama**: a picture that wraps all the way around the horizon (a bundled one, or the user's own photo).

The reference of the controls is in [layers](layers.md#landscape). This page says how to make a picture and what the offsets mean.

## What an equirectangular panorama is

Its width is 360 degrees of azimuth (all the way around), its height is a span of altitude. The usual shapes:

- **A full sphere, 2:1** (for example 4096 x 2048): 180 degrees of altitude, from the zenith to the nadir. Most 360 cameras and phone "photo sphere" modes make this. `vspanDeg` is 180.
- **A band** (for example 4096 x 1024): only the strip around the horizon, say 90 degrees of altitude. Phone "panorama" mode makes a band, but usually not a full 360 degrees: see below. `vspanDeg` is the altitude the picture's height covers (90 for the example).

The picture looks **outward**, as a photo does: going right across the picture you turn clockwise seen from above (north, east, south, west). The component keeps the picture's colours (a panorama is for people, not for measuring), and a transparent pixel (alpha 0) shows the sky through it, so a picture with the sky removed (a PNG or WebP with alpha) shows the stars above the trees.

## Making one from a phone panorama

1. Take the panorama with the phone held upright, turning on the spot all the way around so that the first and last frames overlap. Phone "panorama" modes stop before 360 degrees on some phones: a picture that covers less than 360 degrees cannot be used as it is, because the component wraps the picture around the full circle (a gap would show as a stretched picture). Use a 360-degree mode, a photo-sphere app, or stitch the frames with a stitcher that writes an equirectangular output.
2. Make the picture 2:1 (full sphere) or wider than 3:1 (a band): at most **8192 x 4096** and **20 MB**. 4096 pixels wide is plenty for a phone screen (5 arcminutes a pixel); larger only costs memory.
3. Remove the sky if you want the stars to show above the horizon (a photo editor: select the sky, delete to transparency, export as PNG or WebP). Without it, the picture covers the sky above the horizon as far as the picture goes: for a band, a few tens of degrees.

## What the offsets mean

- **North offset (degrees).** The compass azimuth, east of north, of the picture's **centre column**. If the middle of your picture faces east, the north offset is 90. If you do not know, point the phone's compass at a landmark, or use the Sun or Moon in the picture: turn the offset until the picture's Sun sits on the sky's Sun.
- **Horizon level (degrees, -30 to 30).** Raises the picture's horizon by this much. For a picture whose horizon is not the middle row, or a camera held a little high or low.
- **Tilt (degrees) and tilt azimuth.** For a camera that was not level: the horizon is higher by `tilt * cos(azimuth - tilt azimuth)`, so it is highest toward the tilt azimuth and lowest on the opposite side.
- **Opacity** (0 to 1) and **brightness** (a multiplier, 0 to 2).

## Privacy

A picture the user chooses (their own site photo) **stays on the device**. The demo reads it in the browser with `createImageBitmap`, hands the decoded picture to the component, and keeps it in memory only: it is never uploaded, never stored by the component, never written to a log or sent in a message. Reloading the page forgets it. A host that remembers the picture across visits must store it itself, locally, and say so. A photo's EXIF data (including a GPS position) is dropped by decoding it to pixels; the component never sees it.

## Limits

- At most **8192 x 4096** pixels and, in the demo, 20 MB. A bigger picture is refused with a visible message.
- The GPU holds the picture as RGBA: 4096 x 1024 is 16.8 MB, 8192 x 2048 is 67 MB. If the GPU's `MAX_TEXTURE_SIZE` is smaller than the picture's width the component scales the picture down to it. Real iPhone GPUs were **not** checked here (the limit is usually 16384, general knowledge; the Playwright WebKit run is not an iPhone GPU).
- The mesh is drawn in 0.35 to 3 degree steps, so a picture is exact to a fraction of a pixel at any field of view (a test checks it against the exact projection).
