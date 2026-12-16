# 0007. State in, events out; a theme system whose night theme is strictly red

- Status: Accepted
- Date: 2026-12-16

## Context

The component is embedded in hosts with their own frameworks, state and themes. SkyCtl is used in the dark at a telescope, where a stray blue or green pixel costs night vision.

## Decision

1. The host interface is a custom element `<sky-view>`: **state in** through attributes and properties (`theme`, `ra`, `dec`, `fov`, `layers`, `fov-rect`, `mount`, `selected`, `pack`, `density`, `bodies`, `setView()`), **events out** as DOM CustomEvents (`sky-tap`, `sky-longpress`, `sky-view`). The element holds no clock and no application state; it contains no literal text (labels come from the host or the data). A framework wrapper is about 40 lines ([api](../api.md)).
2. A Go to is the host's job: a tap returns the object id and its RA/Dec, or the sky point under the finger on empty sky. The component never moves a mount.
3. Themes are JSON (with `extends`), or CSS custom properties (`theme="css"`), changeable at runtime on the same element. Built-ins: `default`, `night`, `high-contrast`, `light`. **The `night` theme is red only: G and B are 0 in every token**, asserted by a unit test on the tokens and a pixel test on the rendered image (CPU raster and browser). See [themes](../themes.md).

## Alternatives considered

- A framework-specific component: ties hosts to one framework.
- Deriving night from the host's tokens: a stray blue can enter; a host should pass the built-in.

## Consequences

The API is small and stable to wrap. A host that passes its own tokens loses the red-only guarantee for that theme. The API is pre-0.1 and will change; versioning rules come with 0.1.
