# Campaign for North Africa, digital

A web/PWA version of SPI's *The Campaign for North Africa* with a computer opponent. See [PROGRESS.md](PROGRESS.md).

| Path | What |
|---|---|
| `vendor/engine/` | Submodule: the rules engine ([memoriesadrift/cna-engine](https://github.com/memoriesadrift/cna-engine)), with its own `vendor/cna` data submodule |
| `crates/cna-ai/` | The computer opponent |
| `crates/cna-app/` | The WASM module the page loads: engine bindings plus the opponent |
| `web/` | The UI (Svelte), started from the engine's `web/` |

## Running

Needs Rust with the `wasm32-unknown-unknown` target, `wasm-pack` 0.15.0 and Node.

```powershell
git submodule update --init --recursive
cd web
npm ci
npm run wasm
npm run dev
```

Tests: `cargo test --release` at the top level, and `npm run check` and `npm test` in `web/`.

The UI's online-play screens and `playwright.multiplayer.config.ts` expect the engine's server, which this repository does not build.

## Licence

MIT (see `LICENSE`). `web/` began as cna-engine's UI, MIT, © cna-engine contributors. The rules data in `vendor/engine/vendor/cna` carries its own licences.
