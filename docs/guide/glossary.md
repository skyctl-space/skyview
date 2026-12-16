# Glossary

- **ADR**: architecture decision record, see [adr](../adr/README.md).
- **Body**: a Sun, Moon or planet position supplied by the host.
- **Clean room**: writing code and data independently of a source we may not copy.
- **DrawList**: the backend-neutral description of one frame.
- **FOV rectangle**: the sensor's field of view drawn on the map, with a rotation.
- **Golden**: a committed reference output (JSON or PNG) a test compares with byte for byte.
- **HEALPix**: an equal-area tiling of the sphere, used to slice star data.
- **Host**: the page or application that embeds `<sky-view>`.
- **Pack**: the catalogue data the component draws (stars, objects, lines), supplied by the host.
- **Stereographic projection**: the map projection used by the view.
- **State export**: `getState()`, the JSON of what is drawn, used by tests.
