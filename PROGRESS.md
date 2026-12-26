# Digital Campaign for North Africa: progress

Last updated: 2026-12-26

**Goal:** a web/PWA version of CNA that automates everything that can be automated and provides an AI opponent. Client-side TypeScript UI, playable on mobile. Operation Brevity was chosen as the first scenario.

**In short:** the rules are in, apart from some smaller ones and a few chart numbers. Every scenario can be played, against the computer or by two people at one screen, and all but Brevity with the Logistics Game, the Air Game or both. A long campaign does not work yet with the computer playing: its armies fight little and often go hungry.

The point of it all is quicker games: the engine should take over CNA's tedium. It does the sums and the bookkeeping already, but most supply and air orders are still given by hand.

## Next, in order

1. [ ] **A computer opponent that can run a campaign**: a first round is done. The Axis now leaves Tripoli and makes a few assaults by Game-Turn 30, but more of its units go unfed, and from Game-Turn 60 there is still no real fighting. Next: haul food and fuel forward for the units, and have stacks wait for ammunition instead of outrunning it.
2. [ ] **One full campaign**, computer against computer, to the end. The best run so far reached Game-Turn 80 of 111, on an older version. Costly, so once, after 1.
3. [ ] **The remaining smaller rules**: `vendor/engine/NOT_SIMULATED.md` has the full list.
4. [ ] **Play it by hand** with Logistics and Air on. Nobody has.
5. [ ] **Optional staff** that give the routine supply, truck and air orders for a player, who can overrule them. The computer opponent's own code is a start.
6. [ ] **Put it online**: choose a host and set up CI for this repository.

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
- [x] Review the upstream Logistics and Air specs (upstream PRs #148 and #161)
- [x] Audit `cna` against the rules PDFs, and correct it (`cna` branch `rules-corrections`)
- [x] Land combat fixes and the later Land rules (Layforce, the SAS, sea transport, prisoners, building, replacements)
- [x] Logistics Game (§48–58): playable, still labelled unfinished
- [x] Air Game (§33–47): playable, still labelled unfinished
- [x] Both together
- [x] Infantry and light guns riding in their first-line trucks (Logistics Game)
- [x] Brevity scenario file
- [x] Merge `rules-corrections` into `cna` main

Five rulebook reviews found 63 differences between the code and the rules. Most are fixed, including all 14 of the fourth, which covered what was written from 22:00 on 24 December, and all five of the fifth, on infantry in trucks. None covered the computer opponent or the screens.

### What the audit found

`cna` covers nearly every case, and its land text was largely right. Most errors came from not using the July 2021 errata, the worst of them in Logistics and Air. The repo restates the rules in its author's own words, so the PDFs remain the authority.

These numbers are stand-ins until someone checks the printed charts booklet:

- supply dump counts for The Last Chance and The Long Retreat
- truck losses from barrage (12.46)
- convoy reconnaissance (42.53)
- Commonwealth repair squadron arrivals (22.61)
- the Italian infantry replacement total (20.66)
- flak printed in the off-map boxes, taken from an online redraw of the map

## 2. UI: audit, then adapt or rebuild

- [ ] Play through the existing Svelte UI by hand and list gaps and friction
- [x] Decide: adapt it (its panels were extended, not rebuilt)
- [x] UI for logistics and air
- [ ] Try airdrops, supply flights, raids on Tripoli's port and shipping troops in a browser

## 3. AI for single-player

- [x] `crates/cna-ai`: heuristic opponent (set-up, movement, supply convoys, combat, retreats)
- [x] AI-versus-AI self-play tests pass for every scenario
- [x] Expose it through WASM, with the view and events filtered to the human's side
- [x] Single-player mode in the web UI
- [x] Verify in the browser (computer moves, ZOC declaration, reaction, sealed combat step; not a full game)
- [x] Play the Logistics and Air Games
- [x] First round of making it stronger: it answers enemy ZOCs, keeps supply units near its strongest stacks, and no longer knows which enemy counters are attached
- [ ] Play-test and improve how strongly it plays

It still plays weakly. Against the version before it, it gains about half a victory level a game in the plain Land Game's short scenarios, and nothing measurable with Logistics or Air on. The Commonwealth in The Long Retreat loses more than before. `cargo run --release -p cna-ai --example measure` plays it against itself and prints what each side did. The Axis won all 60 computer-against-computer Brevity games, and with Logistics on many Axis units go unfed. It still passes on reactions, reserves, patrols and the fleet, and uses none of the newest Land orders.

## 4. PWA and mobile-first UI

- [ ] Responsive, touch-first layout. The panels are tested at phone width (390 px), but the layout was not designed for touch
- [x] Manifest, service worker, offline play and saves
- [ ] Shrink the WASM (15.3 MB, 3.0 MB gzipped; `wasm-opt` is switched off because its download failed). The offline cache refuses files over 16.8 MB, so this comes before much more code

## Known issues

- **Old saves** made before 26 December do not load: the rules data was corrected on the 25th, and its commit id, which every save records, changed on the 26th.
- **Decisions waiting for Sam:** should a unit lost for missing its withdrawal still return on schedule (now: no)? Are Benghazi and Tobruk the only ports for Axis replacements (now: yes)?
- **Windows line endings:** with `core.autocrlf=true`, two `cna-web` tests fail. `engine/` is cloned with LF; the fork should add `.gitattributes`.
- **Avast CyberCapture** scans each new build script. Exceptions for `engine\target\*` and `app\target\*` stop it.
- **Online play** screens are still in the app's UI but need the engine's server, which does not compile on Windows. Untested.
