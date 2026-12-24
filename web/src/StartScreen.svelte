<script lang="ts">
  // The first screen (spec, *Save and load*): Continue the autosave if
  // there is one, else a new game of the scenario picked with its seed shown, or a save file.
  // The engine judges the file; its refusal is shown here and nothing
  // starts.
  import { DEFAULT_SCENARIO, type Scenario } from "./engine";
  import { type Account, SIGN_IN_URL } from "./lobby";
  import { parseSeed, randomSeed } from "./saves";
  import type { Side } from "./types";

  let {
    account,
    onlobby,
    autosave,
    error,
    scenarios,
    oncontinue,
    onnew,
    onload,
  }: {
    /** The signed-in account, or null when signed out (or no lobby server answered). */
    account: Account | null;
    onlobby: () => void;
    /** The autosave's clock line, or null when there is none. */
    autosave: string | null;
    /** The engine's refusal of the last file, or null. */
    error: string | null;
    /** The scenarios a new game can start. */
    scenarios: Scenario[];
    oncontinue: () => void;
    onnew: (scenario: string, seed: number, human: Side | null, logistics: boolean, air: boolean) => void;
    onload: (file: File) => void;
  } = $props();

  let seedText = $state(String(randomSeed()));
  const seed = $derived(parseSeed(seedText));
  let scenario = $state(DEFAULT_SCENARIO);
  /** The player's side against the computer, or "both" for two at one screen. */
  let opponent: Side | "both" = $state("cw");
  /** The one scenario the Logistics Game cannot be played in: it has its own sequence of play and no logistics set-up. */
  const NO_LOGISTICS = "operation-brevity";
  let logisticsTicked = $state(false);
  const logistics = $derived(logisticsTicked && scenario !== NO_LOGISTICS);

  /** The unfinished Air Game: the scenarios whose air set-up is built. */
  const AIR_BUILT = [
    "grazianis-offensive",
    "rommels-arrival",
    "operation-crusader",
    "the-last-chance",
    "italian-campaign",
    "desert-fox-campaign",
    "short-campaign-game",
    "the-long-retreat",
    "campaign-game",
  ];
  let airTicked = $state(false);
  const airBuilt = $derived(AIR_BUILT.includes(scenario));
  // The two unfinished games are not joined: ticking one disables the other.
  const air = $derived(airTicked && airBuilt);

  function onfile(e: Event) {
    const input = e.currentTarget as HTMLInputElement;
    const file = input.files?.[0];
    input.value = "";
    if (file) onload(file);
  }
</script>

<div class="start" data-testid="start">
  <section class="card">
    <h1>The Campaign for North Africa</h1>
    <p class="sub">Play the computer, or two at one screen; the engine enforces the rules.</p>
    {#if autosave}
      <p class="autosave">
        <button type="button" class="primary" data-testid="continue" onclick={oncontinue}>Continue</button>
        <span class="where">Autosave at {autosave}</span>
      </p>
    {/if}
    <p class="scenario">
      <label>Scenario
        <select data-testid="scenario" aria-label="Scenario" bind:value={scenario}>
          {#each scenarios as s (s.slug)}<option value={s.slug}>{s.name}</option>{/each}
        </select>
      </label>
    </p>
    <p class="scenario">
      <label>You play
        <select data-testid="opponent" aria-label="You play" bind:value={opponent}>
          <option value="cw">Commonwealth, against the computer</option>
          <option value="axis">Axis, against the computer</option>
          <option value="both">Both sides (two players)</option>
        </select>
      </label>
    </p>
    {#if scenario !== NO_LOGISTICS}
      <p class="scenario">
        <label><input type="checkbox" data-testid="logistics" bind:checked={logisticsTicked} disabled={air} /> Logistics Game (unfinished)</label>
        {#if air}<span class="where">Not yet playable with the Air Game.</span>{/if}
      </p>
      {#if logistics}
        <p class="where" data-testid="logistics-note">
          Supply points in place of supply units: fuel, ammunition, water and stores from dumps and trucks in the unit's own hex, with truck convoys, breakdown, wells, supply dumps, evaporation and hunger to manage. The Axis plans its convoys, which land at ports of limited capacity; coastal ships, shipping between ports and the railway move supplies on. Production, replacements by convoy and the Air Game are not played yet. The computer manages its supply only roughly: expect many Axis units to go hungry.
        </p>
      {/if}
    {/if}
    <p class="scenario">
      <label><input type="checkbox" data-testid="air-game" bind:checked={airTicked} disabled={!airBuilt || logistics} /> Air Game (unfinished)</label>
      <span class="where">{!airBuilt ? "Not built for this scenario: it has no air set-up." : logistics ? "Not yet playable with the Logistics Game." : "Land support, maintenance, air combat, flak, convoy bombing and air reinforcements."}</span>
    </p>
    <p class="new">
      <button type="button" class:primary={!autosave} data-testid="new-game" disabled={seed === null} onclick={() => seed !== null && onnew(scenario, seed, opponent === "both" ? null : opponent, logistics, air)}>New game</button>
      <label>with seed <input type="text" inputmode="numeric" size="12" data-testid="seed" aria-label="Seed" bind:value={seedText} /></label>
      {#if seed === null}<span class="bad">a whole number, please</span>{/if}
    </p>
    <p class="load">
      <label class="file"><span>Load a save…</span><input type="file" accept="application/json,.json" aria-label="Load a save" onchange={onfile} /></label>
    </p>
    <p class="online">
      {#if account}
        <button type="button" data-testid="play-online" onclick={onlobby}>Play online</button>
        <span class="where">as {account.name}</span>
      {:else}
        <a class="button" href={SIGN_IN_URL} data-testid="play-online">Play online</a>
        <span class="where">sign in with Discord</span>
      {/if}
    </p>
    {#if error}
      <p class="error" data-testid="load-error" role="alert">{error}</p>
    {/if}
  </section>
</div>

<style>
  .start {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 1rem;
    font: 15px/1.4 system-ui, sans-serif;
    color: #1b1b1b;
  }
  .card {
    width: min(100%, 440px);
    min-width: 0;
    padding: 1.6rem 1.8rem;
    background: #f4f0e6;
    border: 1px solid #d8d1c0;
    border-radius: 8px;
  }
  h1 {
    margin: 0 0 0.2rem;
    font-size: 24px;
  }
  .sub {
    margin: 0 0 1.2rem;
    color: #555;
  }
  p {
    margin: 0 0 0.8rem;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.6rem;
  }
  button,
  .file,
  a.button {
    font: inherit;
    padding: 0.35rem 0.8rem;
    background: #f2efe6;
    color: #1b1b1b;
    border: 1px solid #b9b2a2;
    border-radius: 4px;
    cursor: pointer;
  }
  a.button {
    text-decoration: none;
  }
  .online {
    padding-top: 0.8rem;
    border-top: 1px solid #d8d1c0;
  }
  button.primary {
    background: #1f2a33;
    color: #f2efe6;
    border-color: #0f161c;
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .where {
    color: #555;
  }
  .scenario label {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    min-width: 0;
    max-width: 100%;
  }
  select {
    min-width: 0;
    max-width: 100%;
  }
  select,
  input[type="text"] {
    font: inherit;
    padding: 0.25rem 0.4rem;
    font-variant-numeric: tabular-nums;
  }
  .file input {
    display: none;
  }
  .bad {
    color: #a4161a;
  }
  .error {
    display: block;
    margin: 0.4rem 0 0;
    padding: 0.5rem 0.6rem;
    background: #fbe3e1;
    border: 1px solid #d9847d;
    border-radius: 4px;
    color: #7a1a1d;
    overflow-wrap: anywhere;
  }
</style>
