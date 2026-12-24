<script lang="ts">
  // Roads, railway, pipeline, air and repair facilities the side to act
  // may begin now (24.5-24.8, 36, 52.24). The engine judges every order.
  import type { Order, View, WorkKind } from "./types";

  let {
    view,
    onsend,
  }: {
    view: View;
    onsend: (o: Order) => Promise<boolean>;
  } = $props();

  const NAMES: Record<WorkKind, string> = {
    road: "Build a road",
    railway: "Lay railway",
    "tear-up-rail": "Tear up the track",
    pipeline: "Lay water pipeline",
    "air-strip": "Clear a landing strip",
    airfield: "Build an airfield",
    "air-level": "Rebuild an air facility level",
    "repair-facility": "Set up a repair facility",
  };
  const options = $derived(view.building_options ?? []);
  const raids = $derived(view.raid_options ?? []);
</script>

{#if raids.length > 0}
  <section class="panel" data-testid="raid-panel">
    <h2>Desert raids (27.91)</h2>
    <ul>
      {#each raids as r (r.piece + r.hex + r.target)}
        <li>
          <button type="button" data-order="raid" title="5 CP and one die" onclick={() => onsend({ raid: { piece: r.piece, hex: r.hex, target: r.target } })}>
            {r.piece}: raid the {r.target} in {r.hex}
          </button>
        </li>
      {/each}
    </ul>
  </section>
{/if}

{#if options.length > 0}
  <section class="panel" data-testid="works-panel">
    <h2>Building (24.5-24.8)</h2>
    <ul>
      {#each options as o (o.work + o.hex)}
        <li>
          <button type="button" data-order="start-work" onclick={() => onsend({ "start-work": { work: o.work, hex: o.hex, builders: o.builders } })}>
            {NAMES[o.work]} at {o.hex}
          </button>
          {#if view.logistics && o.stores + o.fuel > 0}
            ({o.stores} stores{o.fuel > 0 ? `, ${o.fuel} fuel` : ""})
          {/if}
        </li>
      {/each}
    </ul>
  </section>
{/if}

<style>
  .panel {
    font: 14px/1.35 system-ui, sans-serif;
    color: #1b1b1b;
    padding: 0.5rem 0.6rem;
    margin-bottom: 0.6rem;
    background: #f1ebde;
    border: 1px solid #c2b28f;
    border-radius: 4px;
  }
  h2 {
    margin: 0 0 0.3rem;
    font-size: 15px;
  }
  p {
    margin: 0 0 0.3rem;
  }
  ul {
    list-style: none;
    margin: 0 0 0.3rem;
    padding: 0;
    max-height: 14rem;
    overflow-y: auto;
  }
  li {
    margin-bottom: 0.2rem;
  }
  input {
    width: 4em;
  }
</style>
