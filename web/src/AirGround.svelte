<script lang="ts">
  // Air orders given outside the air phase: ground crews drive in their
  // side's truck convoy phase (35.12) and desert raiders attack air
  // facilities in their movement segment (27.53, 27.54). The engine
  // judges; a refusal shows in a toast.
  import { squadronName } from "./air";
  import type { HexId, Order, View } from "./types";

  let {
    view,
    hex = null,
    onorder,
  }: {
    view: View;
    hex?: HexId | null;
    onorder: (o: Order) => Promise<boolean>;
  } = $props();

  const air = $derived(view.air!);
  const side = $derived(view.to_act);
  const driving = $derived(view.clock?.phase === "truck-convoy" && !view.pending);
  const crews = $derived(air.sgsus.filter((g) => g.side === side && g.hex && !g.moved));
  const raiders = $derived(
    view.clock?.segment === "movement" && !view.pending ? Object.values(view.pieces).filter((p) => p.side === side && p.kind === "raider") : [],
  );
  const enemy = $derived(air.facilities.filter((f) => f.side !== side && f.level > 0 && f.hex));

  let crew = $state("");
  let raider = $state("");
  let field = $state("");
  let planes = $state(false);
</script>

{#if side && ((driving && crews.length) || raiders.length)}
  <section class="panel" data-testid="air-ground">
    <h2>Air Game: on the ground</h2>
    {#if driving && crews.length}
      <p>
        <select aria-label="Ground crew" bind:value={crew}>
          <option value="">Ground crew…</option>
          {#each crews as g (g.id)}<option value={g.id}>{g.squadron ? squadronName(g.squadron) : g.id} at {g.hex}</option>{/each}
        </select>
        <button type="button" disabled={!crew || !hex} onclick={() => hex && onorder({ air: { "move-sgsu": { sgsu: crew, to: hex } } })}>Drive to {hex ?? "the selected hex"}</button>
      </p>
    {/if}
    {#if raiders.length}
      <p>
        <select aria-label="Raiders" bind:value={raider}>
          <option value="">Raiders…</option>
          {#each raiders as p (p.id)}<option value={p.id}>{p.id}</option>{/each}
        </select>
        <select aria-label="Facility raided" bind:value={field}>
          <option value="">Facility…</option>
          {#each enemy as f (f.id)}<option value={f.id}>{f.name}</option>{/each}
        </select>
        <label><input type="checkbox" bind:checked={planes} /> the planes</label>
        <button type="button" disabled={!raider || !field} onclick={() => onorder({ air: { raid: { raider, facility: field, planes } } })}>Raid</button>
      </p>
    {/if}
  </section>
{/if}

<style>
  .panel {
    font: 14px/1.35 system-ui, sans-serif;
    color: #1b1b1b;
    padding: 0.5rem 0.6rem;
    margin-bottom: 0.6rem;
    background: #e9edf4;
    border: 1px solid #8f9dbf;
    border-radius: 4px;
  }
  h2 {
    margin: 0 0 0.3rem;
    font-size: 15px;
  }
  p {
    margin: 0 0 0.3rem;
  }
  select {
    max-width: 100%;
  }
</style>
