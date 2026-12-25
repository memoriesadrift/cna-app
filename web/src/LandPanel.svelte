<script lang="ts">
  // The second-round Land rules' optional orders, as the engine offers
  // them: Layforce and the SAS by sea (27.7, 27.8), troops and supply
  // units by sea (30.5, 32.35, 32.36), and the standing choice to let
  // guns take a share of close-assault losses (15.17). Nothing here is
  // ever required, and while a decision is pending the engine takes none
  // of it but going back aboard, so the panel makes room then.
  import { label } from "./counters";
  import { facilityName, placeName } from "./format";
  import type { HexId, Order, PieceId, View } from "./types";

  let {
    view,
    onsend,
  }: {
    view: View;
    onsend: (o: Order) => Promise<boolean>;
  } = $props();

  const options = $derived(view.land2_options);
  let beach: Record<PieceId, HexId> = $state({});
  let port: Record<string, string> = $state({});
  let ticks: Record<string, PieceId[]> = $state({});
  const name = (id: PieceId) => (view.pieces[id] ? label(view.pieces[id]).short : id);
</script>

{#if options && (!view.pending || options.embarks.length > 0)}
  <section class="panel" data-testid="land-panel">
    <h2>Sea and special operations</h2>

    {#each options.landings as o (o.piece)}
      <p>
        {name(o.ship)} can land {name(o.piece)} (27.72, 27.83).
        <select aria-label="Landing hex for {name(o.piece)}" bind:value={beach[o.piece]}>
          {#each o.hexes as hex (hex)}
            <option value={hex}>{hex}</option>
          {/each}
        </select>
        <button type="button" data-order="land-commando" disabled={!beach[o.piece]} onclick={() => onsend({ land: { kind: "land-commando", piece: o.piece, ship: o.ship, hex: beach[o.piece] } })}>Land</button>
      </p>
    {/each}

    {#each options.embarks as o (o.ship)}
      <p>
        <button type="button" data-order="embark-commando" onclick={() => onsend({ land: { kind: "embark-commando", piece: o.piece, ship: o.ship } })}>{name(o.piece)} goes back aboard {name(o.ship)} (27.77)</button>
      </p>
    {/each}

    {#each options.raids as o (o.facility)}
      <p>
        <button type="button" data-order="raid-airfield" onclick={() => onsend({ land: { kind: "raid-airfield", piece: o.piece, facility: o.facility } })}>{name(o.piece)} raids the airfield at {facilityName(o.facility)} (27.85)</button>
      </p>
    {/each}

    {#each options.sea_moves as o (o.from)}
      {@const mine = (ticks[o.from] ?? []).filter((id) => o.pieces.includes(id))}
      <fieldset>
        <legend>By sea from {placeName(o.from)} (30.51)</legend>
        {#each o.pieces as id (id)}
          <label>
            <input type="checkbox" checked={mine.includes(id)} onchange={(e) => (ticks = { ...ticks, [o.from]: (e.target as HTMLInputElement).checked ? [...mine, id] : mine.filter((t) => t !== id) })} />
            {name(id)}
          </label>
        {/each}
        <select aria-label="Port of arrival from {placeName(o.from)}" bind:value={port[o.from]}>
          {#each o.to as to (to)}
            <option value={to}>{placeName(to)}</option>
          {/each}
        </select>
        <button type="button" data-order="sea-move" disabled={mine.length === 0 || !port[o.from]} onclick={() => onsend({ land: { kind: "sea-move", pieces: mine, from: o.from, to: port[o.from] } })}>Ship the units ticked</button>
      </fieldset>
    {/each}

    {#each options.supply_ships as o (o.piece)}
      <p>
        Supply unit at {placeName(o.from)}:
        {#each o.to as to (to)}
          <button type="button" data-order="ship-supply-unit" onclick={() => onsend({ land: { kind: "ship-supply-unit", piece: o.piece, to } })}>Ship to {placeName(to)}</button>
        {/each}
      </p>
    {/each}

    {#each options.replacements as [piece, points] (piece)}
      <p>
        <button type="button" data-order="replace-commando" onclick={() => onsend({ land: { kind: "replace-commando", piece, points } })}>{name(piece)} trains replacements for {points} lost TOE (27.76, 27.89)</button>
      </p>
    {/each}

    {#if view.clock.phase === "arrival" && !view.pending && options.supply_ships.length > 0}
      <p><button type="button" data-order="pass" onclick={() => onsend("pass")}>Ship no supply unit this stage</button></p>
    {/if}

    {#each options.valletta as [ship, out] (ship)}
      <p>
        <button type="button" data-order="valletta" onclick={() => onsend({ land: { kind: "valletta", ship } })}>{name(ship)} sails for {out ? "Valletta" : "Alexandria"} (30.18)</button>
      </p>
    {/each}

    <details data-testid="standing-choices">
      <summary>Standing choices</summary>
      <label>
        Tell enemy patrols each strength (16.51)
        <select value={options.report_bias} onchange={(e) => onsend({ land: { kind: "patrol-report", bias: Number((e.target as HTMLSelectElement).value) } })}>
          {#each [-2, -1, 0, 1, 2] as bias (bias)}
            <option value={bias}>{bias === 0 ? "as it is" : bias > 0 ? `${bias} higher` : `${-bias} lower`}</option>
          {/each}
        </select>
      </label>
      <label>
        <input type="checkbox" checked={options.dummy_report} onchange={(e) => onsend({ land: { kind: "dummy-report", on: (e.target as HTMLInputElement).checked } })} />
        Report my dummy tank formations to enemy patrols as tank battalions (16.45)
      </label>
      <label>
        <input type="checkbox" checked={options.guns_absorb} onchange={(e) => onsend({ land: { kind: "guns-absorb", on: (e.target as HTMLInputElement).checked } })} />
        Let guns take up to a quarter of my close-assault losses (15.17)
      </label>
    </details>
  </section>
{/if}
