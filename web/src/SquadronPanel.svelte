<script lang="ts">
  // The repair squadrons (22.6, 22.7): where each stands, and what the
  // side to act may do with it now. The engine judges every order.
  import type { HexId, Order, View } from "./types";

  let {
    view,
    onsend,
  }: {
    view: View;
    onsend: (o: Order) => Promise<boolean>;
  } = $props();

  const squadrons = $derived((view.squadrons ?? []).filter((s) => s.side === view.to_act));
  let to: Record<number, number> = $state({});
  let tows: Record<string, number> = $state({});
  let reserve: Record<number, string> = $state({});

  const hexOf = (s: (typeof squadrons)[number]): HexId | undefined => (typeof s.at === "object" && "hex" in s.at ? s.at.hex : undefined);
  const name = (s: (typeof squadrons)[number]) => `${s.side === "cw" ? "Tank Delivery Squadron" : "Mobile Tank Repair Squad"} ${s.id}`;
  function towable(hex: HexId) {
    const rows = [
      ...(view.broken_down?.[hex] ?? []).map((w) => ({ ...w, destroyed: false })),
      ...(view.destroyed_tanks?.[hex] ?? []).map((w) => ({ ...w, destroyed: true })),
    ];
    return rows.filter((w) => w.side === view.to_act);
  }
  function move(id: number, path: HexId[], hex: HexId | undefined) {
    const tow = hex
      ? towable(hex)
          .map((w) => ({ weapon: w.weapon, destroyed: w.destroyed, points: tows[`${id} ${w.weapon} ${w.destroyed}`] ?? 0 }))
          .filter((t) => t.points > 0)
      : [];
    return onsend({ "move-squadron": { squadron: id, path, tow } });
  }
</script>

{#if squadrons.length > 0}
  <section class="panel" data-testid="squadron-panel">
    <h2>Tank repair squadrons (22.6, 22.7)</h2>
    <ul>
      {#each squadrons as s (s.id)}
        {@const hex = hexOf(s)}
        {@const paths = view.squadron_moves?.find(([id]) => id === s.id)?.[1] ?? []}
        <li data-squadron={s.id}>
          {name(s)}
          {s.returns ? `eliminated, returns in Game-Turn ${s.returns}` : hex ? `at ${hex}` : "off the map"}
          {#if Object.keys(s.reserve ?? {}).length > 0}, holding {Object.entries(s.reserve ?? {}).map(([w, n]) => `${n} ${w}`).join(", ")}{/if}
          {#if paths.length > 0}
            <select aria-label="Destination of squadron {s.id}" value={to[s.id] ?? 0} onchange={(e) => (to[s.id] = Number((e.target as HTMLSelectElement).value))}>
              {#each paths as path, i (i)}<option value={i}>{path[path.length - 1]}</option>{/each}
            </select>
            {#if hex}
              {#each towable(hex) as w (w.weapon + w.destroyed)}
                <label>tow {w.destroyed ? "destroyed " : ""}{w.weapon} <input type="number" min="0" max={Math.min(3, w.points)} value="0" oninput={(e) => (tows[`${s.id} ${w.weapon} ${w.destroyed}`] = Number((e.target as HTMLInputElement).value))} /></label>
              {/each}
            {/if}
            <button type="button" data-order="move-squadron" onclick={() => move(s.id, paths[to[s.id] ?? 0], hex)}>Move</button>
          {/if}
          {#if view.clock?.phase === "organisation" && hex}
            {@const waiting = view.to_act ? (view.repaired?.[view.to_act]?.[hex] ?? {}) : {}}
            {#each Object.keys(waiting) as w (w)}
              <button type="button" data-order="squadron-reserve" onclick={() => onsend({ "squadron-reserve": { squadron: s.id, name: w, points: 1, load: true } })}>Hold one {w}</button>
            {/each}
            {#each Object.keys(s.reserve ?? {}) as w (w)}
              <button type="button" data-order="squadron-reserve" onclick={() => onsend({ "squadron-reserve": { squadron: s.id, name: w, points: 1, load: false } })}>Hand over one {w}</button>
            {/each}
          {/if}
          {#each (view.squadron_repairs ?? []).filter(([id]) => id === s.id) as [id, weapon, points] (weapon)}
            <button type="button" data-order="squadron-repair" onclick={() => onsend({ "squadron-repair": { squadron: id, weapon } })}>Try {points} destroyed {weapon}</button>
          {/each}
        </li>
      {/each}
    </ul>
  </section>
{/if}
