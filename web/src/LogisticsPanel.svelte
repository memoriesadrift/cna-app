<script lang="ts">
  // Trucks and dumps of the Logistics Game (53, 54), for the clicked hex:
  // the engine judges every order; this only offers what could make sense.
  import { label } from "./counters";
  import { hasPort, hexInfo } from "./map";
  import { stockText, truckText, type SupplySource } from "./logistics";
  import type { HexId, Order, Piece, PieceId, View } from "./types";

  let { view, hex, onorder, blowing = $bindable(null) }: { view: View; hex: HexId; onorder: (o: Order) => void; blowing?: { blower: PieceId; dump: PieceId } | null } = $props();

  const here = $derived(Object.values(view.pieces).filter((p) => p.side === view.to_act && typeof p.location === "object" && "hex" in p.location && p.location.hex === hex));
  const l = $derived(view.logistics ?? {});
  const phase = $derived(view.clock?.phase);
  const organisation = $derived(phase === "organisation");
  const organising = $derived(organisation || phase === "truck-convoy");

  const isDump = (p: Piece) => p.kind === "dump";
  const isUnit = (p: Piece) => p.kind === "combat" || p.kind === "hq";
  const nameOf = (p: Piece) => (p.kind === "dump" || p.kind === "dummy-dump" || p.kind === "convoy" ? `${label(p).short} ${p.id.split(":").pop()}` : label(p).short);

  const sources = $derived(here.filter((p) => l.dumps?.[p.id] || l.lots?.[p.id]));
  const targets = $derived(here.filter((p) => isDump(p) || isUnit(p) || p.kind === "convoy"));
  const truckers = $derived(here.filter((p) => l.lots?.[p.id]));
  const riders = $derived((view.truck_riders ?? []).filter((r) => here.some((p) => p.id === r.piece)));
  const convoys = $derived(here.filter((p) => p.kind === "convoy"));
  const builders = $derived(here.filter((p) => isUnit(p) || p.kind === "convoy"));
  const dumps = $derived(here.filter(isDump));
  const blowers = $derived(here.filter((p) => p.kind === "combat"));
  const hasDump = $derived(here.some((p) => p.kind === "dump" || p.kind === "dummy-dump"));

  let from: PieceId = $state("");
  let to: PieceId = $state("");
  let supply: "fuel" | "ammo" | "stores" | "water" = $state("fuel");
  let points = $state(10);
  let split: PieceId = $state("");
  let light = $state(0);
  let medium = $state(0);
  let heavy = $state(0);
  let convoy: PieceId = $state("");
  let joins: PieceId = $state("");
  let builder: PieceId = $state("");
  let dummy = $state(false);
  let blower: PieceId = $state("");
  let blown: PieceId = $state("");
  let extra = $state(0);

  const well = $derived(["village", "bir"].includes(hexInfo(hex).settlement ?? ""));
  const found = $derived(l.water?.wells?.[hex]);
  const drawers = $derived(here.filter((p) => isUnit(p) || p.kind === "convoy"));
  let drawer: PieceId = $state("");
  const dry = $derived(here.filter((p) => l.water?.thirst?.[p.id]));
  const eaters = $derived(here.filter(isUnit));
  const harbour = $derived(hasPort(hex));
  const engineers = $derived(eaters.filter((p) => view.harbour_engineers?.includes(p.id)));
  let docker: PieceId = $state("");
  const onHalf = $derived(eaters.filter((p) => l.rations?.half?.includes(p.id)));
  const setUp = $derived(!!view.pending && "set-up" in view.pending);
  const retreating = $derived(!!view.pending && "retreat-before-assault" in view.pending);
  const broken = $derived((l.wrecks?.[hex] ?? []).filter((w) => w.side === view.to_act));
  const abandoned = $derived(Object.entries(l.wrecks ?? {}).filter(([, w]) => w.some((x) => x.abandoned)).map(([h]) => h));
  let recoverer: PieceId = $state("");
  let recoverHex: HexId = $state("");
  let loading: PieceId = $state("");
  let load = $state({ fuel: 0, ammo: 0, stores: 0, water: 0 });
  // The inputs start at what the chosen trucks hold.
  $effect(() => {
    const held = l.lots?.[pick(loading, truckers)]?.cargo ?? {};
    load = { fuel: held.fuel ?? 0, ammo: held.ammo ?? 0, stores: held.stores ?? 0, water: held.water ?? 0 };
  });

  // A choice gone from the hex falls back to the first left.
  const pick = (chosen: PieceId, list: Piece[]) => (list.some((p) => p.id === chosen) ? chosen : (list[0]?.id ?? ""));
  const source = $derived(from === "base" && view.to_act === "cw" ? "base" : pick(from, sources) || (view.to_act === "cw" ? "base" : ""));
  const target = $derived(pick(to, targets.filter((p) => p.id !== source)));

  function transfer() {
    const src: SupplySource = source === "base" ? "base" : l.dumps?.[source] ? { dump: source } : { trucks: source };
    onorder({ "transfer-supply": { from: src, to: target, supply, points } });
  }
</script>

{#if view.to_act && (broken.length > 0 || (here.length > 0 && (sources.length > 0 || builders.length > 0)))}
  <section class="panel" data-testid="logistics-panel">
    <h3>Trucks and dumps in {hex}</h3>
    <ul>
      {#each sources as p (p.id)}
        {@const lot = l.lots?.[p.id]}
        <li data-holder={p.id}>{nameOf(p)}: {lot ? `${truckText(lot.trucks)}, ${stockText(lot.cargo ?? {})}` : stockText(l.dumps?.[p.id] ?? {})}</li>
      {/each}
    </ul>
    {#each riders as r (r.piece)}
      <p data-testid="truck-rider" data-unit={r.piece}>
        {nameOf(view.pieces[r.piece])} {r.riding ? "rides in its trucks" : "walks"}{r.why_not ? `: ${r.why_not}` : ""}
        {#if (organisation || phase === "movement-combat") && !retreating && (r.riding || !r.why_not)}
          <button type="button" data-order="carry-infantry" title={organisation ? "Free in the Organisation Phase (8.92)" : "2 CP, in your movement segment (6.3)"} onclick={() => onorder({ "carry-infantry": { piece: r.piece, riding: !r.riding } })}>{r.riding ? "Get out" : "Get in"}</button>
        {/if}
      </p>
    {/each}
    {#if dry.length > 0}
      <p class="short" data-testid="thirsty">Without water: {dry.map(nameOf).join(", ")}</p>
    {/if}
    {#if well && (organisation || phase === "movement-combat") && !retreating && drawers.length > 0}
      <p data-testid="well">
        Well{found?.poisoned ? " (poisoned)" : found?.depleted ? " (dry)" : ""}:
        <select aria-label="Unit at the well" value={pick(drawer, drawers)} onchange={(e) => (drawer = e.currentTarget.value)} data-testid="well-by">{#each drawers as p (p.id)}<option value={p.id}>{nameOf(p)}</option>{/each}</select>
        <button type="button" data-order="draw-water" title="1 CP and a die (52.13)" onclick={() => onorder({ "draw-water": { piece: pick(drawer, drawers) } })}>Draw water</button>
        <button type="button" data-order="poison-well" title="1 CP; succeeds on a 1 (52.16)" onclick={() => onorder({ "poison-well": { piece: pick(drawer, drawers) } })}>Poison</button>
        {#if found?.poisoned}<button type="button" data-order="sweeten-well" title="5 CP; succeeds on 1 to 3 (52.17)" onclick={() => onorder({ "sweeten-well": { piece: pick(drawer, drawers) } })}>Sweeten</button>{/if}
      </p>
    {/if}
    {#if organisation && !view.pending && engineers.length > 0 && harbour}
      <p data-testid="harbour">
        Harbour:
        <select aria-label="Engineers in port" value={pick(docker, engineers)} onchange={(e) => (docker = e.currentTarget.value)}>{#each engineers as p (p.id)}<option value={p.id}>{nameOf(p)}</option>{/each}</select>
        <button type="button" data-order="clear-port" title="Engineers win back a blocked level (55.26)" onclick={() => onorder({ "clear-port": { piece: pick(docker, engineers) } })}>Clear</button>
        <button type="button" data-order="block-port" title="Engineers sink ships: one level (55.22)" onclick={() => onorder({ "block-port": { piece: pick(docker, engineers) } })}>Block</button>
      </p>
    {/if}
    {#if organisation && eaters.length > 0}
      <p data-testid="rations">
        <button type="button" data-order="set-rations" title="2 stores a TOE point instead of 4, only when 4 are not there (51.23)" onclick={() => onorder({ "set-rations": { pieces: eaters.map((p) => p.id), half: onHalf.length < eaters.length } })}>{onHalf.length < eaters.length ? "Allow half rations here" : "Full rations only here"}</button>
      </p>
    {/if}
    {#each broken as w}
      <p data-testid="truck-wreck">{truckText(w.trucks)} {w.abandoned ? "abandoned" : "broken down"} here{w.cargo ? `: ${stockText(w.cargo)}` : ""}
        {#if phase === "repair" && !w.abandoned}<button type="button" data-order="repair-trucks" title="One die (22.23)" onclick={() => onorder({ "repair-trucks": { hex } })}>Repair</button>{/if}
      </p>
    {/each}
    {#if setUp && truckers.length > 0}
      <p>
        <label>Load the trucks of <select value={pick(loading, truckers)} onchange={(e) => (loading = e.currentTarget.value)} data-testid="load-piece">{#each truckers as p (p.id)}<option value={p.id}>{nameOf(p)}</option>{/each}</select></label>
        <label>fuel <input type="number" min="0" bind:value={load.fuel} data-testid="load-fuel" /></label>
        <label>ammo <input type="number" min="0" bind:value={load.ammo} data-testid="load-ammo" /></label>
        <label>stores <input type="number" min="0" bind:value={load.stores} data-testid="load-stores" /></label>
        <label>water <input type="number" min="0" bind:value={load.water} data-testid="load-water" /></label>
        <button type="button" data-order="load-trucks" title="Free at set-up, in place of what they hold (59.45)" onclick={() => onorder({ "load-trucks": { piece: pick(loading, truckers), cargo: { fuel: load.fuel || 0, ammo: load.ammo || 0, stores: load.stores || 0, water: load.water || 0 } } })}>Load</button>
      </p>
    {/if}
    {#if (organisation || phase === "movement-combat") && !retreating && abandoned.length > 0 && builders.length > 0}
      <p>
        <label>Recover abandoned trucks at <select value={abandoned.includes(recoverHex) ? recoverHex : abandoned[0]} onchange={(e) => (recoverHex = e.currentTarget.value)} data-testid="recover-hex">{#each abandoned as h (h)}<option value={h}>{h}</option>{/each}</select></label>
        <label>by <select value={pick(recoverer, builders)} onchange={(e) => (recoverer = e.currentTarget.value)} data-testid="recover-by">{#each builders as p (p.id)}<option value={p.id}>{nameOf(p)}</option>{/each}</select></label>
        <button type="button" data-order="recover-trucks" title="An engineer unit next to them, 10 CP (53.32)" onclick={() => onorder({ "recover-trucks": { piece: pick(recoverer, builders), hex: abandoned.includes(recoverHex) ? recoverHex : abandoned[0] } })}>Recover</button>
      </p>
    {/if}
    {#if retreating && dumps.length > 0 && blowers.length > 0}
      <p>
        <label><input type="checkbox" data-testid="blow-leaving" checked={blowing !== null} onchange={(e) => (blowing = e.currentTarget.checked ? { blower: pick(blower, blowers), dump: pick(blown, dumps) } : null)} /> Blow the dump as the stack retreats (54.14)</label>
        {#if blowing}<span class="hint">by {nameOf(view.pieces[blowing.blower])}: tick it in the stack, then click where to go</span>{/if}
      </p>
    {/if}
    {#if organising && (sources.length > 0 || view.to_act === "cw") && targets.length > 0}
      <p>
        <label>Move <input type="number" min="1" bind:value={points} data-testid="transfer-points" /></label>
        <select bind:value={supply} data-testid="transfer-supply" aria-label="Supply">
          <option value="fuel">fuel</option>
          <option value="ammo">ammunition</option>
          <option value="stores">stores</option>
          <option value="water">water</option>
        </select>
        <label>from <select value={source} onchange={(e) => (from = e.currentTarget.value)} data-testid="transfer-from">{#each sources as p (p.id)}<option value={p.id}>{nameOf(p)}</option>{/each}{#if view.to_act === "cw"}<option value="base">Cairo or Alexandria base</option>{/if}</select></label>
        <label>to <select value={target} onchange={(e) => (to = e.currentTarget.value)} data-testid="transfer-to">{#each targets.filter((p) => p.id !== source) as p (p.id)}<option value={p.id}>{nameOf(p)}</option>{/each}</select></label>
        <button type="button" data-order="transfer-supply" disabled={!source || !target} onclick={transfer}>Transfer</button>
        {#if !organisation}<span class="hint">2 CP to each convoy (53.24)</span>{/if}
      </p>
    {/if}
    {#if organisation && truckers.length > 0}
      <p>
        <label>Detach from <select value={pick(split, truckers)} onchange={(e) => (split = e.currentTarget.value)} data-testid="detach-from">{#each truckers as p (p.id)}<option value={p.id}>{nameOf(p)}</option>{/each}</select></label>
        <label>light <input type="number" min="0" bind:value={light} data-testid="detach-light" /></label>
        <label>medium <input type="number" min="0" bind:value={medium} data-testid="detach-medium" /></label>
        <label>heavy <input type="number" min="0" bind:value={heavy} data-testid="detach-heavy" /></label>
        <button type="button" data-order="detach-trucks" disabled={light + medium + heavy === 0} onclick={() => onorder({ "detach-trucks": { piece: pick(split, truckers), trucks: { light, medium, heavy } } })}>Form a convoy</button>
      </p>
    {/if}
    {#if organisation && convoys.length > 0}
      {@const c = pick(convoy, convoys)}
      {@const others = builders.filter((p) => p.id !== c)}
      {#if others.length > 0}
        <p>
          <label>Join <select value={c} onchange={(e) => (convoy = e.currentTarget.value)} data-testid="attach-convoy">{#each convoys as p (p.id)}<option value={p.id}>{nameOf(p)}</option>{/each}</select></label>
          <label>to <select value={pick(joins, others)} onchange={(e) => (joins = e.currentTarget.value)} data-testid="attach-to">{#each others as p (p.id)}<option value={p.id}>{nameOf(p)}</option>{/each}</select></label>
          <button type="button" data-order="attach-trucks" onclick={() => onorder({ "attach-trucks": { convoy: c, piece: pick(joins, others) } })}>Attach</button>
        </p>
      {/if}
    {/if}
    {#if organisation && !hasDump && builders.length > 0}
      <p>
        <label>Dump built by <select value={pick(builder, builders)} onchange={(e) => (builder = e.currentTarget.value)} data-testid="build-by">{#each builders as p (p.id)}<option value={p.id}>{nameOf(p)}</option>{/each}</select></label>
        <label><input type="checkbox" bind:checked={dummy} data-testid="build-dummy" /> dummy</label>
        <button type="button" data-order="build-dump" title={dummy ? "2 CP" : "3 CP and 10 stores from the hex (R-018)"} onclick={() => onorder({ "build-dump": { piece: pick(builder, builders), dummy } })}>Build</button>
      </p>
    {/if}
    {#if (organisation || phase === "movement-combat") && !retreating && dumps.length > 0 && blowers.length > 0}
      <p>
        <label>Blow <select value={pick(blown, dumps)} onchange={(e) => (blown = e.currentTarget.value)} data-testid="blow-dump">{#each dumps as p (p.id)}<option value={p.id}>{nameOf(p)}</option>{/each}</select></label>
        <label>by <select value={pick(blower, blowers)} onchange={(e) => (blower = e.currentTarget.value)} data-testid="blow-by">{#each blowers as p (p.id)}<option value={p.id}>{nameOf(p)}</option>{/each}</select></label>
        <label>extra thirds of CPA <input type="number" min="0" max="2" bind:value={extra} data-testid="blow-extra" /></label>
        <button type="button" data-order="blow-dump" title="A third of the unit's CPA and one die (54.14)" onclick={() => onorder({ "blow-dump": { piece: pick(blower, blowers), dump: pick(blown, dumps), extra } })}>Blow up</button>
      </p>
    {/if}
  </section>
{/if}

<style>
  .panel {
    margin: 0 0 0.6rem;
  }
  h3 {
    margin: 0 0 0.3rem;
    font-size: 14px;
  }
  ul {
    margin: 0 0 0.4rem;
    padding-left: 1.1rem;
  }
  p {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    align-items: center;
    margin: 0 0 0.4rem;
  }
  input[type="number"] {
    width: 4.5em;
  }
  .short {
    color: #9b1c1c;
  }
  .hint {
    color: #555;
  }
</style>
