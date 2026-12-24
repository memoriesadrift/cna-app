<svelte:options namespace="svg" />

<script lang="ts">
  // The Air Game on the map: facilities (which are on the map for both
  // sides), a side's own SGSUs away from them, the hexes missions are
  // bound for, and roads and railways bombed out. It draws the view's
  // `air` and nothing the view does not hold.
  import { centre } from "./geom";
  import type { AirView } from "./types";

  let { air }: { air: AirView | undefined } = $props();

  const fields = $derived((air?.facilities ?? []).filter((f) => f.hex));
  const crews = $derived((air?.sgsus ?? []).filter((g) => g.hex && !g.facility));
  /** 35.11: the enemy's crews away from any facility. */
  const theirs = $derived((air?.enemy_sgsus ?? []).filter((g) => !fields.some((f) => f.hex === g.hex)));
  const own = $derived((air?.flights ?? []).flatMap((f) => (f.hex ? [{ side: f.side, hex: f.hex }] : [])));
  const bound = $derived([...new Map([...own, ...(air?.contacts ?? [])].map((c) => [`${c.side}|${c.hex}`, c])).values()]);
  const cuts = $derived([...new Set([...(air?.roads_cut ?? []), ...(air?.rail_cut ?? [])])]);
  const at = (hex: string, dx: number, dy: number) => {
    const [x, y] = centre(hex);
    return `translate(${x + dx} ${y + dy})`;
  };
</script>

{#if air}
  <g class="air-layer" data-testid="air-layer">
    {#each fields as f (f.id)}
      <g class="field side-{f.side}" data-facility={f.id} transform={at(f.hex!, 0, 16)}>
        <title>{f.name}: {f.kind}, level {f.level}</title>
        <rect x="-7" y="-3" width="14" height="6" rx="1" />
        <text y="2.4">{f.level}</text>
      </g>
    {/each}
    {#each crews as g (g.id)}
      <g class="crew side-{g.side}" transform={at(g.hex!, -8, 0)}>
        <title>Ground crew {g.id}</title>
        <circle r="3" />
      </g>
    {/each}
    {#each theirs as g (`${g.side}|${g.hex}`)}
      <g class="crew side-{g.side}" data-enemy-crew={g.hex} transform={at(g.hex, -8, 0)}>
        <title>Enemy ground crew</title>
        <circle r="3" />
      </g>
    {/each}
    {#each bound as c (`${c.side}|${c.hex}`)}
      <g class="mission side-{c.side}" data-mission={c.hex} transform={at(c.hex, c.side === "axis" ? -7 : 7, -9)}>
        <title>Air missions over {c.hex}</title>
        <path d="M0,-5 L5,4 L0,2 L-5,4 Z" />
      </g>
    {/each}
    {#each cuts as h (h)}
      <g class="cut" data-cut={h} transform={at(h, 0, 0)}>
        <title>Road or railway bombed out</title>
        <path d="M-5,-5 L5,5 M-5,5 L5,-5" />
      </g>
    {/each}
  </g>
{/if}

<style>
  .air-layer {
    pointer-events: none;
  }
  .side-axis rect,
  .side-axis circle,
  .side-axis path {
    fill: #7a2e2e;
  }
  .side-cw rect,
  .side-cw circle,
  .side-cw path {
    fill: #2e4d7a;
  }
  rect,
  circle,
  .mission path {
    stroke: #fff;
    stroke-width: 0.7;
  }
  text {
    fill: #fff;
    font: 5px system-ui, sans-serif;
    text-anchor: middle;
  }
  .cut path {
    stroke: #c00;
    stroke-width: 1.6;
    fill: none;
  }
</style>
