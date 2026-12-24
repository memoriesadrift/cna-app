<script lang="ts">
  // The Axis's cargo plan for a Game-Turn (56.2): rows of lane, OpStage
  // and supply points. The engine judges the whole plan.
  import type { Stock } from "./logistics";
  import type { Order, Shipment, View } from "./types";

  let { view, onorder }: { view: View; onorder: (o: Order) => void } = $props();

  /** The lanes into Axis ports, by their chart numbers. */
  const LANES = [
    { lane: 2, to: "Tripoli" },
    { lane: 3, to: "Benghazi" },
    { lane: 6, to: "Tobruk" },
  ];
  const KINDS = ["ammo", "fuel", "stores"] as const;

  const open = $derived(Object.entries(view.logistics?.sea?.open ?? {})[0]);
  const turn = $derived(Number(open?.[0] ?? 0));
  const tons = $derived(open?.[1]?.tons ?? 0);

  let rows: Shipment[] = $state([]);
  let seeded = 0;
  // The staff's suggestion fills the table, once for each Game-Turn.
  $effect(() => {
    if (turn && seeded !== turn) {
      seeded = turn;
      rows = (view.convoy_suggestion ?? []).map((s) => ({ ...s, cargo: { ...s.cargo } }));
    }
  });

  function set(i: number, key: (typeof KINDS)[number], value: number) {
    const cargo: Stock = { ...rows[i].cargo, [key]: Math.max(0, Math.floor(value || 0)) };
    rows[i] = { ...rows[i], cargo };
  }
  const full = (s: Stock) => ({ ammo: s.ammo ?? 0, fuel: s.fuel ?? 0, stores: s.stores ?? 0, water: 0 });
  const send = () =>
    onorder({ "plan-convoys": { turn, shipments: rows.filter((r) => KINDS.some((k) => (r.cargo[k] ?? 0) > 0)).map((r) => ({ ...r, cargo: full(r.cargo) })) } });
</script>

<div data-testid="convoy-plan">
  <p>Game-Turn {turn}: up to <strong data-testid="convoy-tons">{tons}</strong> tons of cargo (56.22). Each port takes only so much in an OpStage (55.14); three-quarters of the fuel is lost on landing (58.3).</p>
  <table>
    <thead><tr><th>Lane</th><th>Stage</th><th>Ammo</th><th>Fuel</th><th>Stores</th><th></th></tr></thead>
    <tbody>
      {#each rows as r, i (i)}
        <tr data-shipment={i}>
          <td><select aria-label="Lane" value={r.lane} onchange={(e) => (rows[i] = { ...r, lane: Number(e.currentTarget.value) })}>{#each LANES as l (l.lane)}<option value={l.lane}>{l.lane} {l.to}</option>{/each}</select></td>
          <td><select aria-label="Stage" value={r.stage} onchange={(e) => (rows[i] = { ...r, stage: Number(e.currentTarget.value) })}>{#each [1, 2, 3] as s (s)}<option value={s}>{s}</option>{/each}</select></td>
          {#each KINDS as k (k)}<td><input type="number" min="0" aria-label={k} value={r.cargo[k] ?? 0} onchange={(e) => set(i, k, Number(e.currentTarget.value))} /></td>{/each}
          <td><button type="button" aria-label="Remove row" onclick={() => (rows = rows.filter((_, j) => j !== i))}>×</button></td>
        </tr>
      {/each}
    </tbody>
  </table>
  <p class="buttons">
    <button type="button" data-order="add-shipment" onclick={() => (rows = [...rows, { stage: 1, lane: 3, cargo: {} }])}>Add a row</button>
    <button type="button" data-order="plan-convoys" onclick={send}>Send the plan</button>
    <button type="button" data-order="pass" onclick={() => onorder("pass")}>Ship nothing</button>
  </p>
</div>

<style>
  table {
    border-collapse: collapse;
    margin-bottom: 0.3rem;
  }
  input {
    width: 5em;
  }
  td,
  th {
    padding: 0.1rem 0.15rem;
    text-align: left;
  }
</style>
