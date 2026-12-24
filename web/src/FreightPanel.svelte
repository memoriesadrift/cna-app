<script lang="ts">
  // The Logistics Game's long haul for the side to act: coastal ships
  // (56.3x), port-to-port shipping and the railway (54.3x). The engine
  // judges every order.
  import { stockText } from "./logistics";
  import type { Order, View } from "./types";

  let { view, onorder }: { view: View; onorder: (o: Order) => void } = $props();

  const KINDS = ["ammo", "fuel", "stores", "water"] as const;
  const PORTS = ["tripoli", "benghazi", "derna", "tobruk", "bardia", "sollum", "mersa-matruh", "alexandria"];

  const l = $derived(view.logistics ?? {});
  const phase = $derived(view.clock?.phase);
  const side = $derived(view.to_act);
  const ships = $derived(side === "axis" && phase === "truck-convoy" ? Object.entries(l.sea?.ships ?? {}) : []);
  const shipping = $derived(side === "cw" && phase === "organisation" && !view.pending);
  const railing = $derived(side === "cw" && phase === "rail" && !view.pending);

  let supply: (typeof KINDS)[number] = $state("stores");
  let points = $state(100);
  let port = $state("benghazi");
  let from = $state("alexandria");
  let to = $state("mersa-matruh");
  let railFrom = $state("");
  let railTo = $state("");
  const line = $derived(view.railway ?? []);
  // Base to railhead unless chosen otherwise.
  const start = $derived(line.includes(railFrom) ? railFrom : (line[line.length - 1] ?? ""));
  const end = $derived(line.includes(railTo) ? railTo : (line[0] ?? ""));
  const at = (s: { port: string } | { sea: { to: string; left: number } }) => ("port" in s ? `in ${s.port}` : `at sea, ${s.sea.left} hexes short of ${s.sea.to}`);
</script>

{#if ships.length > 0 || shipping || railing}
  <section class="panel" data-testid="freight-panel">
    <h3>{railing ? "Supplies by rail" : shipping ? "Shipping between ports" : "Coastal ships"}</h3>
    <p>
      <select aria-label="Freight supply" bind:value={supply}>{#each KINDS as k (k)}<option value={k}>{k}</option>{/each}</select>
      <label>points <input type="number" min="1" bind:value={points} data-testid="freight-points" /></label>
    </p>
    {#if ships.length > 0}
      <p><label>Sail for <select bind:value={port} data-testid="ship-port">{#each PORTS as p (p)}<option value={p}>{p}</option>{/each}</select></label></p>
      <ul>
        {#each ships as [id, s] (id)}
          <li data-ship={id}>
            Ship {id.toUpperCase()} {at(s.at)}, {s.cargo ? stockText({ [s.cargo[0]]: s.cargo[1] }) : "empty"}
            {#if "port" in s.at}
              <button type="button" data-order="load-ship" onclick={() => onorder({ "load-ship": { ship: id, supply, points } })}>Load</button>
              <button type="button" data-order="sail-ship" onclick={() => onorder({ "sail-ship": { ship: id, port } })}>Sail</button>
              {#if s.cargo}<button type="button" data-order="unload-ship" onclick={() => onorder({ "unload-ship": { ship: id } })}>Unload</button>{/if}
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
    {#if shipping}
      <p>
        <label>From <select bind:value={from} data-testid="ship-from">{#each PORTS as p (p)}<option value={p}>{p}</option>{/each}</select></label>
        <label>to <select bind:value={to} data-testid="ship-to">{#each PORTS as p (p)}<option value={p}>{p}</option>{/each}</select></label>
        <button type="button" data-order="ship-supplies" onclick={() => onorder({ "ship-supplies": { from, to, supply, points } })}>Ship</button>
      </p>
    {/if}
    {#if railing}
      <p>
        <label>From <select value={start} onchange={(e) => (railFrom = e.currentTarget.value)} data-testid="rail-from">{#each line as h (h)}<option value={h}>{h}</option>{/each}</select></label>
        <label>to <select value={end} onchange={(e) => (railTo = e.currentTarget.value)} data-testid="rail-to">{#each line as h (h)}<option value={h}>{h}</option>{/each}</select></label>
        <button type="button" data-order="rail-supplies" title="1,500 tons an OpStage each way, one kind of supply (54.32, 54.33)" onclick={() => onorder({ "rail-supplies": { from: start, to: end, supply, points } })}>Rail</button>
        <button type="button" data-order="rail-water" title="This month's water run: nothing else moves by rail this OpStage (54.34)" onclick={() => onorder("rail-water")}>Haul water this stage</button>
      </p>
    {/if}
  </section>
{/if}

<style>
  .panel {
    font: 14px/1.35 system-ui, sans-serif;
    margin-bottom: 0.6rem;
  }
  input {
    width: 6em;
  }
  h3 {
    margin: 0 0 0.3rem;
    font-size: 15px;
  }
  p {
    margin: 0 0 0.3rem;
  }
</style>
