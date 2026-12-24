<script lang="ts">
  // Replacement points (20.4x, 20.6, 20.7): what may be planned from the
  // production charts now, what is on its way, and, in the truck convoy
  // phase, where waiting points may walk or drive. The engine judges all.
  import type { Order, View } from "./types";

  let {
    view,
    onsend,
  }: {
    view: View;
    onsend: (o: Order) => Promise<boolean>;
  } = $props();

  const options = $derived(view.production_options ?? []);
  const moves = $derived(view.replacement_moves ?? []);
  const coming = $derived((view.production?.lots ?? []).filter((l) => !l.landed));
  const training = $derived(view.production?.training ?? []);
  let points: Record<string, number> = $state({});
  let port: string = $state("");
  let stage = $state(1);
  let to: Record<string, number> = $state({});
  const ports = $derived(view.to_act === "cw" ? ["cairo", "alexandria"] : ["benghazi", "tobruk"]);
  const at = $derived(ports.includes(port) ? port : ports[0]);
</script>

{#if options.length > 0 || moves.length > 0 || coming.length > 0 || training.length > 0}
  <section class="panel" data-testid="production-panel">
    <h2>Replacements (20.0)</h2>
    {#if options.length > 0}
      <p>Plan for Game-Turn {options[0].turn}. Land at
        <select aria-label="Replacement port" value={at} onchange={(e) => (port = (e.target as HTMLSelectElement).value)}>
          {#each ports as p (p)}<option value={p}>{p}</option>{/each}
        </select>
        {#if view.to_act === "axis"}
          in OpStage
          <select aria-label="Replacement OpStage" bind:value={stage}>
            {#each [1, 2, 3] as s (s)}<option value={s}>{s}</option>{/each}
          </select>
        {:else}
          spread over the OpStages.
        {/if}
      </p>
      <ul>
        {#each options as o (o.nation + o.item)}
          {@const key = o.nation + o.item}
          <li>
            {o.name}: up to {o.room}{o.tonnage ? `, ${o.tonnage} tons each` : ""}
            <input type="number" min="1" max={o.room} value={points[key] ?? 1} aria-label="Points of {o.name}" oninput={(e) => (points[key] = Number((e.target as HTMLInputElement).value))} />
            <button type="button" data-order="plan-replacements" onclick={() => onsend({ "plan-replacements": { nation: o.nation, item: o.item, points: points[key] ?? 1, stage, port: at } })}>Plan</button>
          </li>
        {/each}
      </ul>
    {/if}
    {#if moves.length > 0}
      <ul>
        {#each moves as m (m.from + m.name)}
          {@const key = m.from + m.name}
          <li>
            {m.points} {m.name} in {m.from} to
            <select aria-label="Destination of {m.name} in {m.from}" value={to[key] ?? 0} onchange={(e) => (to[key] = Number((e.target as HTMLSelectElement).value))}>
              {#each m.to as path, i (i)}<option value={i}>{path[path.length - 1]}</option>{/each}
            </select>
            <button type="button" data-order="move-replacements" disabled={m.to.length === 0} onclick={() => onsend({ "move-replacements": { from: m.from, path: m.to[to[key] ?? 0], name: m.name, points: m.points } })}>Move</button>
          </li>
        {/each}
      </ul>
    {/if}
    {#if coming.length > 0}
      <p>Coming:</p>
      <ul>
        {#each coming as l, i (i)}<li>{l.points} {l.nation} {l.item} at {l.port}, GT{l.turn}/{l.stage}</li>{/each}
      </ul>
    {/if}
    {#if training.length > 0}
      <p>Training:</p>
      <ul>
        {#each training as t, i (i)}<li>{t.points} {t.name} in {t.hex}, {t.left} OpStages to go</li>{/each}
      </ul>
    {/if}
  </section>
{/if}
