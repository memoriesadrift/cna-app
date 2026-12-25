# Campaign for North Africa, digital

A web/PWA version of SPI's *The Campaign for North Africa* with a computer opponent. See [PROGRESS.md](PROGRESS.md).

| Path | What |
|---|---|
| `vendor/engine/` | Submodule: the rules engine ([memoriesadrift/cna-engine](https://github.com/memoriesadrift/cna-engine)), with its own `vendor/cna` data submodule |
| `crates/cna-ai/` | The computer opponent |
| `crates/cna-app/` | The WASM module the page loads: engine bindings plus the opponent |
| `web/` | The UI (Svelte), started from the engine's `web/` |

## What can be played

New games use the Land Game with §32's abstract supply. The start screen
also offers the Logistics Game (§48–58), labelled unfinished, in every
scenario but Operation Brevity; see the engine's
[README](vendor/engine/README.md) and
[NOT_SIMULATED.md](vendor/engine/NOT_SIMULATED.md). The computer manages its
supply only roughly there, and orders no trucks by convoy.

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

## The Air Game (unfinished)

Tick "Air Game" on the start screen (off by default). It is offered for every scenario and campaign with an air set-up, which is all of them but Operation Brevity. It runs with either the abstract logistics or the Logistics Game. What it does not do is listed in `vendor/engine/NOT_SIMULATED.md`, under *The Air Game* and *The two games together*.

To try it: pick a scenario, choose "both" sides or one against the computer, tick the box. At set-up each side may rebase squadrons and move pilots before passing. In play the panel asks for missions, answers to the enemy's missions, maintenance, and at each OpStage's start the strategic stage (Malta raids, convoys).

With the Logistics Game ticked too, aircraft fuel, bomb loads, ground crews and anti-aircraft ammunition come out of its dumps, the air strikes its convoys, ports, dumps and trucks, and the air panel shows what each facility has to draw on. Both games are unfinished. The computer keeps its airfields supplied only roughly.

## Offline and installing

A production build (`npm run build`, then `npm run preview`) is an installable PWA. After one online visit it loads, and single-player games play, offline. A new build is downloaded in the background and applied only when the player accepts the prompt or closes every tab of the app. `npm run dev` has no service worker. Service workers need HTTPS or `localhost`, and the manifest assumes the app is served from the root of its host. The icons are in `web/public/`.

## Licence

MIT (see `LICENSE`). `web/` began as cna-engine's UI, MIT, © cna-engine contributors. The rules data in `vendor/engine/vendor/cna` carries its own licences.
