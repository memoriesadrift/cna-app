<script lang="ts">
  // Prisoners just taken may be moved up to three hexes by their captor
  // (28.12), and no hex keeps more than 40 (28.14). The engine judges.
  import type { HexId, Order, View } from "./types";

  let {
    view,
    onsend,
  }: {
    view: View;
    onsend: (o: Order) => Promise<boolean>;
  } = $props();

  const waiting = $derived(typeof view.pending === "object" && view.pending && "shift-prisoners" in view.pending ? view.pending["shift-prisoners"] : null);
  const paths = $derived(view.shift_options ?? []);
  let to: HexId | undefined = $state();
  let points: number | undefined = $state();
  const chosen = $derived(paths.find((p) => p[p.length - 1] === to) ?? paths[0]);
</script>

{#if waiting}
  <section class="panel" data-testid="pending" data-kind="shift-prisoners">
  <div data-testid="shift-panel">
    <h2>Prisoners (28.12)</h2>
    <p>{waiting.points} prisoner points taken in {waiting.hex} may be moved up to three hexes now.</p>
    {#if chosen}
      <label>Move <input type="number" min="1" max={waiting.points} value={points ?? waiting.points} aria-label="Prisoner points to move" oninput={(e) => (points = Number((e.target as HTMLInputElement).value))} /></label>
      to
      <select aria-label="Where the prisoners go" value={chosen[chosen.length - 1]} onchange={(e) => (to = (e.target as HTMLSelectElement).value as HexId)}>
        {#each paths as path, i (i)}<option value={path[path.length - 1]}>{path[path.length - 1]}</option>{/each}
      </select>
      <button type="button" data-order="shift-prisoners" onclick={async () => (await onsend({ "shift-prisoners": { path: chosen, points: points ?? waiting.points } })) && (points = undefined)}>Move them</button>
    {/if}
    <button type="button" data-order="pass" onclick={() => onsend("pass")}>Leave them there</button>
  </div>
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
  input {
    width: 4em;
  }
</style>
