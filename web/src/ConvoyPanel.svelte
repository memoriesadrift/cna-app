<script lang="ts">
  // The Axis's cargo plan for a Game-Turn (56.2): rows of lane, OpStage
  // and supply points. The engine judges the whole plan.
  import type { Stock, TruckPoints } from "./logistics";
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

  const CLASSES = ["light", "medium", "heavy"] as const;
  /** Truck points planned to sail in the Game-Turn now being planned (20.6). */
  const planned = $derived(view.logistics?.sea?.scheduled?.[String(turn)]);
  /** Trucks are planned two Game-Turns ahead (20.66). */
  const later = $derived(view.clock.game_turn + 2);
  let order: TruckPoints = $state({ light: 0, medium: 0, heavy: 0 });

  let rows: Shipment[] = $state([]);
  let seeded = 0;
  // The staff's suggestion fills the table, once for each Game-Turn.
  $effect(() => {
    if (turn && seeded !== turn) {
      seeded = turn;
      rows = (view.convoy_suggestion ?? []).map((s) => ({ ...s, cargo: { ...s.cargo } }));
    }
  });

  function setTrucks(i: number, key: (typeof CLASSES)[number], value: number) {
    rows[i] = { ...rows[i], trucks: { ...rows[i].trucks, [key]: Math.max(0, Math.floor(value || 0)) } };
  }
  function set(i: number, key: (typeof KINDS)[number], value: number) {
    const cargo: Stock = { ...rows[i].cargo, [key]: Math.max(0, Math.floor(value || 0)) };
    rows[i] = { ...rows[i], cargo };
  }
  const full = (s: Stock) => ({ ammo: s.ammo ?? 0, fuel: s.fuel ?? 0, stores: s.stores ?? 0, water: 0 });
  const points = (t?: TruckPoints) => ({ light: t?.light ?? 0, medium: t?.medium ?? 0, heavy: t?.heavy ?? 0 });
  const carries = (r: Shipment) => KINDS.some((k) => (r.cargo[k] ?? 0) > 0) || CLASSES.some((c) => (r.trucks?.[c] ?? 0) > 0);
  const send = () =>
    onorder({ "plan-convoys": { turn, shipments: rows.filter(carries).map((r) => ({ ...r, cargo: full(r.cargo), trucks: points(r.trucks) })) } });
</script>

<div data-testid="convoy-plan">
  <p>Game-Turn {turn}: up to <strong data-testid="convoy-tons">{tons}</strong> tons of cargo (56.22). Each port takes only so much in an OpStage (55.14); three-quarters of the fuel is lost on landing (58.3).</p>
  {#if planned}
    <p data-testid="trucks-due">Truck points waiting to sail: {CLASSES.map((c) => `${planned[c] ?? 0} ${c}`).join(", ")}. They have first call on the space (20.64).</p>
  {/if}
  <div class="wide">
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
        {#if planned}
          <tr>
            <td colspan="6">
              Trucks aboard:
              {#each CLASSES as c (c)}<label>{c} <input type="number" min="0" aria-label={`${c} trucks`} value={r.trucks?.[c] ?? 0} onchange={(e) => setTrucks(i, c, Number(e.currentTarget.value))} /></label> {/each}
            </td>
          </tr>
        {/if}
      {/each}
    </tbody>
  </table>
  </div>
  <p class="buttons">
    <button type="button" data-order="add-shipment" onclick={() => (rows = [...rows, { stage: 1, lane: 3, cargo: {} }])}>Add a row</button>
    <button type="button" data-order="plan-convoys" onclick={send}>Send the plan</button>
    <button type="button" data-order="pass" onclick={() => onorder("pass")}>Ship nothing</button>
  </p>
  <p data-testid="truck-order">
    Trucks to sail in Game-Turn {later} (20.6):
    {#each CLASSES as c (c)}
      <label>{c} <input type="number" min="0" aria-label={`order ${c} trucks`} value={order[c]} onchange={(e) => (order = { ...order, [c]: Math.max(0, Math.floor(Number(e.currentTarget.value) || 0)) })} /></label>
    {/each}
    <button type="button" data-order="schedule-trucks" onclick={() => onorder({ "schedule-trucks": { trucks: points(order) } })}>Order trucks</button>
  </p>
</div>

<style>
  table {
    border-collapse: collapse;
    margin-bottom: 0.3rem;
  }
  .wide {
    overflow-x: auto;
  }
  input {
    width: 3.5em;
  }
  td,
  th {
    padding: 0.1rem 0.15rem;
    text-align: left;
  }
</style>
