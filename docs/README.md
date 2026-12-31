# skyview documentation

| Section | What is in it |
|---|---|
| [Getting started](guide/getting-started.md) | build, run the examples, put `<sky-view>` on a page |
| [Concepts](guide/concepts.md) | frames and projection, layers, themes, data packs, the host interface |
| [API reference](guide/api-reference.md) | generated from `sky-view.d.ts`; the prose is [api.md](api.md) |
| [Layers](layers.md) | every layer: id, default, group, what it draws, theme colour |
| [Time and bodies](ephemeris.md) | sidereal time, the Sun, Moon and planets the component computes: sources, accuracy, the test of each line |
| [Pack format](pack-format.md) | the open data format: manifest, stars, names, lines, objects, licences |
| [Data sources](data-sources.md) | catalogues used and refused, their licences, how to reproduce the pack |
| [Testing guide](guide/testing-guide.md) | run each test layer, update goldens and review the diff, add a gesture test; the strategy is [testing.md](testing.md) |
| [Demo guide](guide/demo.md) | the demo app (planned; see the status there) |
| [Contributing](guide/contributing.md) | the clean-room rule, the ADR process, releases and pinning |
| [Glossary](guide/glossary.md) | terms used in the code and the docs |
| [Pack index](pack-index.md) | how a host trusts a downloadable pack: the index it ships, the checks, no downgrade |
| [Releasing](releasing.md) | what a release contains, how it is built and verified, how to cut v0.1.0 |
| [Security](security.md) | what the component trusts, the findings of the 2026-12-16 review and what became of each |
| [Decisions (ADRs)](adr/README.md) | why things are as they are |
| [Sky service for AI assistants](design/sky-mcp-service.md) | proposal (not built): a read-only MCP sky service, local first, hosted later |

Existing reference pages: [api.md](api.md), [testing.md](testing.md), [themes.md](themes.md), [integration.md](integration.md).

Anything not measured is marked as such. Checks: `node scripts/check-docs.mjs` (relative links resolve, every ADR has its headings) and `node scripts/gen-api-doc.mjs --check` run in CI.
