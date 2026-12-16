# Getting started

## Build and run

Needs the Rust toolchain of `rust-toolchain.toml`, `wasm-bindgen-cli` at the version in `Cargo.lock`, Node (LTS) and Python 3. The commands are in the [README](../../README.md#build-and-test).

```sh
npm ci
TEST=1 scripts/build-wasm.sh && scripts/assemble.sh && scripts/build-react-example.sh
python3 scripts/serve.py 8000      # then open http://localhost:8000/index.html
```

Other example pages: `framing.html`, `themes.html`, `planetary.html`, `react.html` (in `examples/`).

## On a page

```html
<script type="module" src="pkg/sky-view.js"></script>
<sky-view theme="night" ra="83.8" dec="-5.4" fov="20" style="height: 400px"></sky-view>
```

The element listens for `sky-tap` (the object id and its RA/Dec, or the empty-sky point) and `sky-view` (the view changed). See [concepts](concepts.md) and the [API reference](api-reference.md).
