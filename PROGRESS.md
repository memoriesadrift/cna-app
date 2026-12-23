# Digital Campaign for North Africa: progress

Last updated: 2026-12-23

**Goal:** a web/PWA version of CNA that automates everything that can be automated and provides an AI opponent. Client-side TypeScript UI, playable on mobile. Operation Brevity was chosen as the first scenario.

## Foundations

- [x] Rules PDFs, counters and map scan collected (`rules_pdfs/`)
- [x] Reference repositories cloned (`reference/`)
- [x] Toolchain on Windows: Rust, `wasm32-unknown-unknown`, `wasm-pack` 0.15.0, MSVC Build Tools
- [x] Upstream engine built, tested and run in the browser
- [x] Working clone in `engine/` (branch `external-player`; remotes `origin`, our fork, and `upstream`)
- [x] Split into two repositories: `engine/` (rules only) and `app/` (AI, UI, this file), with the engine pinned at `app/vendor/engine`
- [x] Single-player against a first computer opponent

## 1. Own the engine; add the Logistics and Air Games

`basmith7/cna-engine` (MIT) and `basmith7/cna` (data CC0; rules and rulings text CC-BY-SA-4.0) are both archived on GitHub (checked 2026-12-23). Forking and extending them is permitted: keep the MIT notice, and attribute and share alike any rules or rulings text we adapt.

- [x] Fork `cna-engine` to `memoriesadrift`
- [x] Fork `cna` (the data submodule) to `memoriesadrift`
- [x] Repoint `vendor/cna` at the fork
- [x] Add the fork as `origin` in `engine/`
- [x] Commit locally
- [x] Push `engine` (branch `external-player`)
- [x] Create `memoriesadrift/cna-app` and push
- [ ] Review the upstream Logistics and Air specs (upstream PRs #148 and #161)
- [ ] **Audit `cna` for completeness against the rules PDFs** (see note below); do this before building the Logistics and Air Games
- [ ] Logistics Game (§48–58)
- [ ] Air Game (§33–47)
- [ ] Brevity scenario file

### Note: is everything from the rulebook in `cna`?

`cna`'s GitHub description says it covers only the **Land Game** rules. Its README says Land, Logistics and Air, and it does contain `rules/logistics/`, `rules/air/` and data tables for both. Its coverage report also claims those sections, but we have not verified any of this. Neither claim should be taken on trust.

The audit needs to check, against `rules_pdfs/`, that the following are present and correct:

- Air Game (§33–47)
- Logistics Game (§48–58)
- Every other section, case, table and chart in the rulebook, including errata
- Scenario set-ups, including their air and logistics blocks

The repo restates the rules in its author's own words, so the PDFs remain the authority.

## 2. UI: audit, then adapt or rebuild

- [ ] Play through the existing Svelte UI and list gaps and friction
- [ ] Decide: adapt it or build our own
- [ ] UI for logistics and air

## 3. AI for single-player

- [x] `crates/cna-ai`: heuristic opponent (set-up, movement, supply convoys, combat, retreats)
- [x] AI-versus-AI self-play tests pass for every scenario
- [x] Expose it through WASM, with the view and events filtered to the human's side
- [x] Single-player mode in the web UI
- [x] Verify in the browser (computer moves, ZOC declaration, reaction, sealed combat step; not a full game)
- [ ] Play-test and improve how strongly it plays

Not yet handled by the AI (it passes): reactions, off-map moves, reserves, reorganisation, repair, construction, patrols, rail, raiders and ship stations.

## 4. PWA and mobile-first UI

- [ ] Responsive, touch-first layout
- [ ] Manifest, service worker, offline play and saves
- [ ] Shrink the WASM (8.6 MB, 1.6 MB gzipped; `wasm-opt` is switched off because its download failed)

## Known issues

- **Engine soft-lock (upstream):** attack assignments that together owe more ammunition than the supply unit holds are accepted, after which both the assault and passing are refused (32.21, R-120). The AI avoids it; a human player can still hit it.
- **Windows line endings:** with `core.autocrlf=true`, two `cna-web` tests fail. `engine/` is cloned with LF; the fork should add `.gitattributes`.
- **Avast CyberCapture** scans each new build script. Exceptions for `engine\target\*` and `app\target\*` stop it.
- **Online play** screens are still in the app's UI but need the engine's server.
