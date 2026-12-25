# Campaign for North Africa, digital

A web/PWA version of SPI's *The Campaign for North Africa* with a computer opponent. See [PROGRESS.md](PROGRESS.md).

| Path | What |
|---|---|
| `vendor/engine/` | Submodule: the rules engine ([memoriesadrift/cna-engine](https://github.com/memoriesadrift/cna-engine)), with its own `vendor/cna` data submodule |
| `crates/cna-ai/` | The computer opponent |
| `crates/cna-app/` | The WASM module the page loads: engine bindings plus the opponent |
| `web/` | The UI (Svelte), started from the engine's `web/` |

## What can be played

Every scenario and campaign in the rules data, against the computer or by two people at one screen:

- Operation Brevity, a small training scenario and the quickest way in
- Graziani's Offensive, Rommel's Arrival (the Race for Tobruk), Operation Crusader, The Last Chance and The Long Retreat
- the Italian, Desert Fox, shorter and full campaigns

New games use the Land Game with §32's abstract supply. In every scenario but Brevity the start screen also offers the **Logistics Game** (§48–58), the **Air Game** (§33–47) or both. They are playable but still labelled unfinished: the engine's [NOT_SIMULATED.md](vendor/engine/NOT_SIMULATED.md) lists what each leaves out.

What to expect:

- **The computer is a weak opponent, and long campaigns stall.** It can play the shorter scenarios through, but in a campaign its armies stop fighting around Game-Turn 17. It has not yet played the full 111 turns to the end.
- **You give most supply and air orders by hand.** The engine does the sums and checks every order. Automating the routine orders is planned.
- **Logistics and Air have had little human play.** They are covered by automated tests, but nobody has played a whole game with them by hand.

## Running

Needs Rust with the `wasm32-unknown-unknown` target, `wasm-pack` 0.15.0 and Node.

```powershell
git submodule update --init --recursive
cd web
npm ci
npm run wasm
npm run dev
```

Tests: `cargo test --release` at the top level for the computer opponent; `npm run check`, `npm test` and `npm run e2e` (Playwright, against a production build) in `web/`. The engine's own tests run in `vendor/engine`.

To watch the computer play itself, with a save each Game-Turn:

```powershell
cargo run --release -p cna-ai --example campaign -- operation-crusader --modules joint --seed 1 --turns 3 --dir target/crusader
```

The UI's online-play screens and `playwright.multiplayer.config.ts` expect the engine's server, which this repository does not build.

## The Logistics and Air Games

Tick either or both on the start screen; both are off by default.

**Logistics** replaces abstract supply with fuel, ammunition, stores and water held in dumps, trucks and units. You run truck convoys, Axis shipping and ports, the Commonwealth railway, building and replacements. Infantry and light guns can ride in their own trucks ("Get in" in the Logistics panel).

**Air** adds squadrons, pilots and ground crews. At set-up each side may rebase squadrons and move pilots before passing. In play the panel asks for missions, answers to the enemy's missions, maintenance and, as each Operations Stage opens, the strategic stage (raids on Malta, convoys). It runs with either kind of supply.

**Together**, aircraft fuel, bomb loads, ground crews and anti-aircraft ammunition come out of the dumps, and aircraft strike convoys, ports, dumps and trucks. The computer keeps its airfields supplied only roughly.

## Offline and installing

A production build (`npm run build`, then `npm run preview`) is an installable PWA. After one online visit it loads, and single-player games play, offline. A new build is downloaded in the background and applied only when the player accepts the prompt or closes every tab of the app. `npm run dev` has no service worker. Service workers need HTTPS or `localhost`, and the manifest assumes the app is served from the root of its host. The icons are in `web/public/`.

## Licence

MIT (see `LICENSE`). `web/` began as cna-engine's UI, MIT, © cna-engine contributors. The rules data in `vendor/engine/vendor/cna` carries its own licences.
