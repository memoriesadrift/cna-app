<script lang="ts">
  // The Air Game (§33–47), unfinished: the air set-up, the Land Support
  // Air Phase's sealed missions, and tactical maintenance. Every order is
  // the engine's to judge; a refusal shows in a toast.
  import { missionWords, squadronName } from "./air";
  import { sideName } from "./clock";
  import type { AirOrder, AirSquadron, HexId, Mission, Order, Side, Sortie, View } from "./types";

  let {
    view,
    hex = null,
    onorder,
  }: {
    view: View;
    /** The selected hex, offered as a target. */
    hex?: HexId | null;
    onorder: (o: Order) => Promise<boolean>;
  } = $props();

  const air = $derived(view.air!);
  const pending = $derived(view.pending);
  const step = $derived(pending && "air" in pending ? pending.air.step : null);
  const setUp = $derived(pending && "set-up" in pending && air.unconfirmed.includes(pending["set-up"].side) ? pending["set-up"].side : null);
  const side: Side | null = $derived(setUp ?? (pending && "air" in pending ? pending.air.waiting[0] : null));
  const squadrons = $derived(air.squadrons.filter((s) => s.side === side));
  const own = $derived(air.facilities.filter((f) => f.side === side && f.level > 0));
  const enemy = $derived(air.facilities.filter((f) => f.side !== side && f.level > 0 && f.hex));

  /** One row to fly from: a squadron's planes of a type at a facility. */
  const rows = $derived(squadrons.flatMap((s) => s.planes.map((p) => ({ s, p, key: `${s.id}|${p.type}|${p.facility}` }))));

  const KINDS = [
    ["transfer", "Transfer to"],
    ["bomb-troops", "Bomb troops"],
    ["bomb-trucks", "Bomb trucks"],
    ["bomb-dump", "Bomb supply"],
    ["bomb-facility", "Bomb air facility"],
    ["bomb-fortification", "Bomb fortification"],
    ["strafe-infantry", "Strafe infantry"],
    ["strafe-trucks", "Strafe trucks"],
    ["strafe-dump", "Strafe supply"],
    ["strafe-aircraft", "Strafe parked aircraft"],
    ["recon", "Reconnoitre"],
  ] as const;

  let row = $state("");
  let count = $state(1);
  let kind: (typeof KINDS)[number][0] = $state("transfer");
  let facility = $state("");
  let target = $state("");
  let sorties: Sortie[] = $state([]);

  // A new side or step starts a fresh list: missions are secret.
  $effect(() => {
    void side;
    void step;
    sorties = [];
    row = "";
  });
  $effect(() => {
    if (hex) target = hex;
  });

  const toFacility = $derived(kind === "transfer" || kind === "bomb-facility" || kind === "strafe-aircraft");
  const choices = $derived(kind === "transfer" ? own : enemy);

  function mission(): Mission | null {
    const at = toFacility ? facility : target.trim().toUpperCase();
    if (!at) return null;
    if (kind === "transfer") return { transfer: { to: at } };
    if (kind === "recon") return { recon: { hex: at } };
    if (kind === "bomb-facility") return { bomb: { target: { facility: { facility: at } } } };
    if (kind === "strafe-aircraft") return { strafe: { target: { aircraft: { facility: at } } } };
    const [verb, what] = kind.split("-") as ["bomb" | "strafe", string];
    const body = { [what]: { hex: at } } as never;
    return verb === "bomb" ? { bomb: { target: body } } : { strafe: { target: body } };
  }

  function add() {
    const r = rows.find((r) => r.key === row);
    const m = mission();
    if (r && m) sorties = [...sorties, { squadron: r.s.id, from: r.p.facility, count, mission: m }];
  }

  const send = (o: AirOrder) => onorder({ air: o });
  const total = (s: AirSquadron, k: "total" | "fuelled" | "armed" | "refitted") => s.planes.reduce((n, p) => n + p[k], 0);
  const where = (s: AirSquadron) => [...new Set(s.planes.map((p) => p.facility))].join(", ");
  let based = $state("");
</script>

{#if side}
  <section class="panel" data-testid="air-panel">
    <h2>Air Game (unfinished) · {sideName(side)}</h2>
    {#if setUp}
      <p>Aircraft, squadrons and ground crews start as laid out below (60.32, 60.42). Rebase any squadron, then confirm.</p>
    {:else if step === "missions"}
      <p>Land Support Air Phase: commit this side's missions in secret (33.0). No air combat or flak is simulated yet.</p>
    {:else}
      <p>Tactical maintenance (38.0): refuel, arm and refit.</p>
    {/if}

    <details open={!!setUp || step === "maintenance"}>
      <summary>{squadrons.length} squadrons · {own.length} facilities</summary>
      <ul data-testid="air-squadrons">
        {#each squadrons as s (s.id)}
          <li data-squadron={s.id}>
            <strong>{squadronName(s.id)}</strong>: {s.planes.map((p) => `${p.total} ${p.name}`).join(", ") || "no planes"} at {where(s) || "–"}
            <span class="state">fuelled {total(s, "fuelled")}, armed {total(s, "armed")}, refitted {total(s, "refitted")} of {total(s, "total")}{s.lost ? `, ${s.lost} lost` : ""}{s.down ? `, ${s.down} down` : ""}</span>
            {#if step === "maintenance"}
              <span class="buttons">
                <button type="button" onclick={() => send({ refuel: { squadron: s.id } })}>Refuel</button>
                <button type="button" onclick={() => send({ arm: { squadron: s.id } })}>Arm</button>
                <button type="button" onclick={() => send({ refit: { squadron: s.id } })}>Refit</button>
              </span>
            {/if}
          </li>
        {/each}
      </ul>
    </details>

    {#if setUp}
      <p class="form">
        <select aria-label="Squadron to rebase" bind:value={row}>
          <option value="">Squadron…</option>
          {#each squadrons as s (s.id)}<option value={s.id}>{squadronName(s.id)}</option>{/each}
        </select>
        <select aria-label="New base" bind:value={based}>
          <option value="">Base…</option>
          {#each own as f (f.id)}<option value={f.id}>{f.name} ({f.kind})</option>{/each}
        </select>
        <button type="button" disabled={!row || !based} onclick={() => send({ base: { squadron: row, facility: based } })}>Rebase</button>
      </p>
      <button type="button" class="primary" data-testid="air-confirm" onclick={() => onorder("pass")}>Confirm air set-up</button>
    {:else if step === "missions"}
      <p class="form">
        <select aria-label="Planes" data-testid="air-planes" bind:value={row}>
          <option value="">Planes…</option>
          {#each rows as r (r.key)}
            <option value={r.key}>{squadronName(r.s.id)} · {r.p.total} {r.p.name} at {r.p.facility} (range {r.p.range}, {r.p.fuelled} fuelled)</option>
          {/each}
        </select>
        <input type="number" min="1" max="18" aria-label="Number of planes" data-testid="air-count" bind:value={count} />
        <select aria-label="Mission" data-testid="air-kind" bind:value={kind}>
          {#each KINDS as [value, words] (value)}<option {value}>{words}</option>{/each}
        </select>
        {#if toFacility}
          <select aria-label="Facility" data-testid="air-facility" bind:value={facility}>
            <option value="">Facility…</option>
            {#each choices as f (f.id)}<option value={f.id}>{f.name}</option>{/each}
          </select>
        {:else}
          <input type="text" size="7" aria-label="Target hex" data-testid="air-hex" placeholder="hex" bind:value={target} />
        {/if}
        <button type="button" data-testid="air-add" disabled={!row} onclick={add}>Add</button>
      </p>
      <ul data-testid="air-sorties">
        {#each sorties as s, i (i)}
          <li>{s.count} from {squadronName(s.squadron)} at {s.from}: {missionWords(s.mission)} <button type="button" onclick={() => (sorties = sorties.filter((_, j) => j !== i))}>Remove</button></li>
        {/each}
      </ul>
      <button type="button" class="primary" data-testid="air-commit" disabled={sorties.length === 0} onclick={() => send({ fly: { sorties } })}>Commit missions</button>
      <button type="button" data-testid="air-pass" onclick={() => onorder("pass")}>Fly nothing</button>
    {:else}
      <button type="button" class="primary" data-testid="air-maintain-all" onclick={() => send("maintain-all")}>Maintain all</button>
      <button type="button" data-testid="air-done" onclick={() => onorder("pass")}>Done</button>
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
  ul {
    margin: 0.2rem 0 0.4rem;
    padding-left: 1rem;
    max-height: 14rem;
    overflow: auto;
  }
  .state {
    display: block;
    color: #555;
  }
  .form {
    display: flex;
    flex-wrap: wrap;
    gap: 0.3rem;
  }
  .form select {
    max-width: 100%;
  }
  input[type="number"] {
    width: 4rem;
  }
</style>
