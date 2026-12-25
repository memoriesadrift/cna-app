<script lang="ts">
  // The Air Game (§33–47), unfinished: the air set-up, the Land Support
  // Air Phase's sealed missions, and tactical maintenance. Every order is
  // the engine's to judge; a refusal shows in a toast.
  import { laneName, LANE_NUMBERS, boxName, missionWords, squadronName } from "./air";
  import { sideName } from "./clock";
  import type { AirLoad, AirOrder, AirSquadron, AirTactics, HexId, Mission, Order, Side, Sortie, View } from "./types";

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
  /** In the air phase the squadrons held for the strategic war are not offered; over the convoys only they are. */
  const offered = $derived(rows.filter((r) => (step === "missions" ? !air.strategic.includes(r.s.id) : step === "convoy" ? air.strategic.includes(r.s.id) : true)));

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
    ["bomb-port", "Bomb port"],
    ["bomb-mine", "Mine harbour"],
    ["bomb-road", "Bomb road"],
    ["bomb-railway", "Bomb railway"],
    ["bomb-flak", "Bomb AA guns"],
    ["strafe-port", "Strafe port (with a raid)"],
    ["strafe-pipeline", "Strafe water pipeline"],
    ["cap-offensive", "Offensive patrol"],
    ["cap-defensive", "Defensive patrol"],
    ["flak-suppression", "Suppress flak"],
    ["transport", "Fly troops or supply to"],
    ["bomb-box-port", "Bomb a Tripoli box port"],
    ["box-cap", "Patrol a Tripoli box"],
    ["supply", "Fly supply points to"],
    ["airdrop", "Airdrop unit at"],
    ["supply-drop", "Airdrop supplies at"],
  ] as const;


  let row = $state("");
  let count = $state(1);
  let kind = $state<(typeof KINDS)[number][0]>("transfer");
  /** 41.8: the ports only with the Logistics Game, where their level counts. */
  const kinds = $derived(KINDS.filter(([k]) => (k === "bomb-box-port" ? air.later && air.joint && side === "cw" : k === "box-cap" ? air.later && side === "axis" : k === "supply" || k === "supply-drop" || k === "strafe-pipeline" ? air.later && air.joint : k === "airdrop" ? air.later : true)));
  let load: AirLoad = $state({ fuel: 0, ammo: 0, stores: 0, water: 0 });
  const toBox = $derived(kind === "bomb-box-port" || kind === "box-cap");
  let facility = $state("");
  let target = $state("");
  let unit = $state("");
  let night = $state(false);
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

  const toFacility = $derived(kind === "transfer" || kind === "transport" || kind === "supply" || kind === "bomb-facility" || kind === "strafe-aircraft");
  const choices = $derived(kind === "transfer" || kind === "transport" || kind === "supply" ? own : enemy);
  /** What transports may take: infantry (42.3) and supply units (47.35). */
  const troops = $derived(Object.values(view.pieces).filter((p) => p.side === side && (p.kind === "combat" || (!air.joint && (p.kind === "supply-unit" || p.kind === "dummy-supply-unit")))));

  // The strategic air war (41.65): who is held for it, and the convoys.
  let held: string[] = $state([]);
  let lane = $state(2);
  let convoyKind: "convoy-recon" | "convoy-cap" | "convoy-bomb" | "convoy-suppress" | "malta-cap" | "malta-bomb" = $state("convoy-cap");
  let torpedoes = $state(false);
  let level = $state(0);
  $effect(() => {
    void side;
    void step;
    held = [];
    level = 0;
    convoyKind = step === "strategic" ? "convoy-recon" : "convoy-cap";
  });

  const maltaFields = $derived(air.facilities.filter((f) => ["takali", "luqa", "safi", "hal-far", "kalafrana", "valletta"].includes(f.id)));
  let maltaField = $state("luqa");

  function addConvoy() {
    const r = rows.find((r) => r.key === row);
    if (!r) return;
    if (step === "convoy" && (convoyKind === "malta-cap" || convoyKind === "malta-bomb")) {
      const mission: Mission = convoyKind === "malta-cap" ? "malta-cap" : { bomb: { target: { facility: { facility: maltaField } } } };
      sorties = [...sorties, { squadron: r.s.id, from: r.p.facility, count, mission }];
      return;
    }
    const kind = step === "strategic" ? "convoy-recon" : convoyKind === "convoy-recon" ? "convoy-cap" : convoyKind;
    const mission: Mission = kind === "convoy-suppress" ? { "convoy-suppress": { lane } } : kind === "convoy-bomb" ? { "convoy-bomb": { lane, ...(torpedoes ? { torpedoes } : {}) } } : kind === "convoy-cap" ? { "convoy-cap": { lane } } : { "convoy-recon": { lane } };
    sorties = [...sorties, { squadron: r.s.id, from: r.p.facility, count, mission }];
  }

  const plan = () => send({ plan: { squadrons: [...new Set([...held, ...sorties.map((s) => s.squadron)])], recon: sorties, ...(level ? { raid: level } : {}) } });

  // Answers to the missions in the air.
  let intercepting: number[] = $state([]);
  let scrambleRow = $state("");
  let scrambleTo = $state("");
  let scrambleNight = $state(false);
  let moveRow = $state("");
  let crew = $state("");
  let trucks = $state("");
  const convoys = $derived(Object.values(view.pieces).filter((p) => p.side === side && p.kind === "convoy"));
  let moveTo = $state("takali");
  function maltaMove() {
    const r = rows.find((r) => r.key === moveRow);
    if (r) send({ "malta-move": { squadron: r.s.id, from: r.p.facility, to: moveTo, count } });
  }
  let fights: HexId[] = $state([]);
  let aborting: string[] = $state([]);
  const contested = $derived([...new Set(air.contacts.map((c) => c.hex))]);
  $effect(() => {
    void side;
    void step;
    intercepting = [];
    scrambleRow = "";
    scrambleTo = "";
    fights = [];
    aborting = [];
  });

  function respond() {
    const r = rows.find((r) => r.key === scrambleRow);
    const scrambles = r && scrambleTo ? [{ squadron: r.s.id, from: r.p.facility, count, hex: scrambleTo, ...(scrambleNight ? { night: true } : {}) }] : [];
    send({ respond: { intercepts: intercepting.map((i) => air.intercepts[i]), scrambles } });
  }

  // Standing choices: sent as they are made, and the step goes on.
  const tactics = $derived((side && air.tactics?.[side]) || { surplus: "weakest" as const, screened: "spread" as const });
  const setTactics = (t: Partial<AirTactics>) => send({ tactics: { ...tactics, ...t } });
  let crewTo = $state("");
  const nominate = (id: string, on: boolean) => {
    const named = (air.withdraw_named ?? []).filter((s) => s !== id);
    send({ "nominate-withdrawal": { squadrons: on ? [...named, id] : named } });
  };
  const flakReserve = $derived((side && air.flak_reserve?.[side]) || 0);
  const crews = $derived(air.sgsus.filter((g) => g.side === side && g.hex));
  /** Hexes where this side attacks without being asked (45.14). */
  const attacking = $derived(new Set(air.flights.flatMap((f) => (f.side === side && f.hex && typeof f.mission === "object" && "cap" in f.mission && f.mission.cap.offensive ? [f.hex] : []))));

  function setFallback(sgsu: string, choice: string) {
    const to = choice === "hold" ? "hold" : choice === "nearest" || !hex ? null : { to: hex };
    send({ fallback: { sgsu, to } });
  }

  function engage() {
    const abort = aborting.map((k) => {
      const [squadron, hex] = k.split("|");
      return { squadron, hex };
    });
    send({ engage: { fight: fights, abort } });
  }

  // Pilots moved between fighter squadrons (40.13).
  let pilotsFrom = $state("");
  let pilotsTo = $state("");
  const fighters = $derived(squadrons.filter((s) => s.planes.some((p) => p.class === "fighter")));
  function movePilot() {
    const from = fighters.find((s) => s.id === pilotsFrom);
    const rating = Number(Object.keys(from?.pilots ?? {}).pop());
    if (from && pilotsTo && Number.isFinite(rating)) send({ pilots: { from: pilotsFrom, to: pilotsTo, rating, count: 1 } });
  }

  function mission(): Mission | null {
    const at = toFacility || toBox ? facility : target.trim().toUpperCase();
    if (!at) return null;
    if (kind === "transfer") return { transfer: { to: at } };
    if (kind === "recon") return { recon: { hex: at } };
    if (kind === "transport") return unit ? { transport: { to: at, unit } } : null;
    if (kind === "cap-offensive" || kind === "cap-defensive") return { cap: { hex: at, offensive: kind === "cap-offensive" } };
    if (kind === "flak-suppression") return { "flak-suppression": { hex: at } };
    if (kind === "bomb-box-port") return { bomb: { target: { "box-port": { facility: at } } } };
    if (kind === "supply") return Object.values(load).some((n) => n > 0) ? { supply: { to: at, load: { ...load } } } : null;
    if (kind === "airdrop") return unit ? { airdrop: { hex: at, unit } } : null;
    if (kind === "supply-drop") return load.ammo || load.stores ? { "supply-drop": { hex: at, load: { fuel: 0, water: 0, ammo: load.ammo, stores: load.stores } } } : null;
    if (kind === "box-cap") return { "box-cap": { facility: at } };
    if (kind === "bomb-facility") return { bomb: { target: { facility: { facility: at } } } };
    if (kind === "strafe-aircraft") return { strafe: { target: { aircraft: { facility: at } } } };
    const [verb, what] = kind.split("-") as ["bomb" | "strafe", string];
    const body = { [what]: { hex: at } } as never;
    return verb === "bomb" ? { bomb: { target: body } } : { strafe: { target: body } };
  }

  function add() {
    const r = rows.find((r) => r.key === row);
    const m = mission();
    if (r && m) sorties = [...sorties, { squadron: r.s.id, from: r.p.facility, count, mission: m, ...(night ? { night } : {}) }];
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
    {:else if step === "strategic"}
      <p>Strategic air planning, once a Game-Turn: hold squadrons for the strategic war (they fly no land support until next Game-Turn){side === "cw" ? " and send reconnaissance over the convoy lanes" : ""} (41.65).</p>
    {:else if step === "convoy"}
      <p>Convoy stage: {side === "cw" ? "bomb the convoys your reconnaissance found, or cover your bombers" : "fly cover over your convoys"}. No aircraft based in Africa flies cover (41.63).</p>
      <p data-testid="air-convoys">
        {#if side === "axis"}
          {#if air.joint}
            At sea: {air.at_sea.map((c) => `${laneName(c.lane)} with ${c.tons} tons`).join("; ") || "nothing"}.
          {:else}
            At sea: {air.convoys.map((c) => `${laneName(c.lane)} with ${c.supply} supply units, ${c.depots} depots, ${c.motorisation} motorisation`).join("; ") || "nothing"}.
          {/if}
        {:else}
          Found: {air.found.map(laneName).join(", ") || "no convoy"}.
        {/if}
      </p>
    {:else if step === "missions"}
      <p>Land Support Air Phase: commit this side's missions in secret (33.0).</p>
    {:else if step === "respond"}
      <p>The missions are up. Intercept, scramble, or neither (40.27, 40.3).</p>
    {:else if step === "engage"}
      <p>Choose where to fight and which missions turn back (39.3).</p>
      <p class="warning" role="note" data-testid="air-cancel-warning">
        <strong>Passing can cancel your raid.</strong> Where both sides have planes over a hex and either has a patrol there, and neither side asks to fight, every mission in that hex is cancelled and goes home, yours included (45.14). Tick the hex to fight for it. An offensive patrol or a scramble attacks without being asked.
      </p>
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

    {#if air.joint}
      <details open={step === "maintenance" || step === "missions"} data-testid="air-stocks">
        <summary>Supplies the facilities draw on (38.0)</summary>
        <p>Each plane takes its fuel rating; arming takes an Ammunition Point a squadron and one a bomber load; a refit takes a Store Point.{setUp ? " What the scenario lists for the facilities arrives when you confirm the set-up." : ""}</p>
        <ul>
          {#each own as f (f.id)}
            {@const stock = air.stocks[f.id]}
            {#if stock !== undefined && (stock === null || squadrons.some((s) => s.planes.some((p) => p.facility === f.id)) || crews.some((g) => g.facility === f.id))}
              <li data-stock={f.id}>
                <strong>{f.name}</strong>:
                {#if stock === null}
                  never short
                {:else}
                  Fuel {stock.fuel ?? "unlimited"}, Ammunition {stock.ammo ?? "unlimited"}, Stores {stock.stores ?? "unlimited"}, Water {stock.water ?? "unlimited"}
                {/if}
                {#if air.sgsus.some((g) => g.facility === f.id && air.unsupplied.includes(g.id))}<span class="warning">A ground crew here went short (35.14).</span>{/if}
              </li>
            {/if}
          {/each}
        </ul>
      </details>
    {/if}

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
    {:else if step === "strategic" || step === "convoy"}
      {#if step === "strategic"}
        <ul data-testid="air-held">
          {#each squadrons as s (s.id)}
            <li><label><input type="checkbox" value={s.id} bind:group={held} /> Hold {squadronName(s.id)}: {s.planes.map((p) => `${p.total} ${p.name}`).join(", ")} at {where(s)}</label></li>
          {/each}
        </ul>
      {/if}
      {#if step === "strategic" && side === "axis"}
        <p class="form">
          <label>Raid on Malta (44.24)
            <select data-testid="air-raid" bind:value={level}>
              <option value={0}>none</option>
              <option value={1}>level I</option>
              <option value={2}>level II</option>
              <option value={3}>level III</option>
              <option value={4}>level IV</option>
            </select>
          </label>
        </p>
      {/if}
      {#if step === "convoy" && side === "axis" && air.raid}
        <p data-testid="air-raid-allowance">Malta raid, level {air.raid.level}: {Object.entries(air.raid_allowance ?? {}).map(([type, [own, outside]]) => `${type.split(":").pop()}: ${own} from Italy and Sicily, ${outside} join from outside`).join("; ") || "nothing may fly"} (44.25).</p>
      {/if}
      {#if step === "convoy" || side === "cw"}
        <p class="form">
          <select aria-label="Planes" data-testid="air-planes" bind:value={row}>
            <option value="">Planes…</option>
            {#each offered as r (r.key)}
              <option value={r.key}>{squadronName(r.s.id)} · {r.p.total} {r.p.name} at {r.p.facility} (range {r.p.range}, {r.p.fuelled} fuelled)</option>
            {/each}
          </select>
          <input type="number" min="1" max="18" aria-label="Number of planes" data-testid="air-count" bind:value={count} />
          {#if step === "convoy"}
            <select aria-label="Mission" data-testid="air-kind" bind:value={convoyKind}>
              <option value="convoy-cap">Cover</option>
              {#if side === "cw"}<option value="convoy-bomb">Bomb</option>{/if}
              {#if side === "cw" && air.later && air.joint && step === "convoy"}<option value="convoy-suppress">Suppress convoy flak</option>{/if}
              <option value="malta-cap">Cover over Malta</option>
              {#if side === "axis" && air.raid}<option value="malta-bomb">Raid a Malta field</option>{/if}
            </select>
            {#if convoyKind === "convoy-bomb"}
              <label><input type="checkbox" data-testid="air-torpedoes" bind:checked={torpedoes} /> Torpedoes</label>
            {/if}
          {/if}
          {#if convoyKind === "malta-bomb"}
            <select aria-label="Malta field" data-testid="air-malta-field" bind:value={maltaField}>
              {#each maltaFields as f (f.id)}<option value={f.id}>{f.name} (level {f.level})</option>{/each}
            </select>
          {:else if convoyKind !== "malta-cap"}
            <select aria-label="Convoy lane" data-testid="air-lane" bind:value={lane}>
              {#each LANE_NUMBERS as n (n)}<option value={n}>{laneName(n)}</option>{/each}
            </select>
          {/if}
          <button type="button" data-testid="air-add" disabled={!row} onclick={addConvoy}>{step === "strategic" ? "Add reconnaissance" : "Add"}</button>
        </p>
        <ul data-testid="air-sorties">
          {#each sorties as s, i (i)}
            <li>{s.count} from {squadronName(s.squadron)} at {s.from}: {missionWords(s.mission)} <button type="button" onclick={() => (sorties = sorties.filter((_, j) => j !== i))}>Remove</button></li>
          {/each}
        </ul>
      {/if}
      {#if step === "strategic"}
        <button type="button" class="primary" data-testid="air-plan" disabled={held.length === 0 && sorties.length === 0 && level === 0} onclick={plan}>Commit the plan</button>
      {:else}
        <button type="button" class="primary" data-testid="air-commit" disabled={sorties.length === 0} onclick={() => send({ fly: { sorties } })}>Commit missions</button>
      {/if}
      <button type="button" data-testid="air-pass" onclick={() => onorder("pass")}>{step === "strategic" ? "Nothing strategic" : "Fly nothing"}</button>
    {:else if step === "missions"}
      {#if air.later && side === "cw"}
        <p class="form">
          {#each air.malta_guns ?? [] as [item, waiting] (item)}
            <button type="button" data-testid="air-malta-guns" onclick={() => send({ "malta-guns": { item } })}>Send a {item === "heavy-aa" ? "heavy (4 points)" : "light (1 point)"} AA replacement to Malta ({waiting} waiting, 44.18)</button>
          {/each}
          <select aria-label="Malta planes" data-testid="air-malta-planes" bind:value={moveRow}>
            <option value="">Move on Malta…</option>
            {#each rows.filter((r) => maltaFields.some((f) => f.id === r.p.facility)) as r (r.key)}
              <option value={r.key}>{squadronName(r.s.id)} at {r.p.facility}</option>
            {/each}
          </select>
          <select aria-label="Malta destination" data-testid="air-malta-to" bind:value={moveTo}>
            {#each maltaFields as f (f.id)}<option value={f.id}>{f.name}</option>{/each}
          </select>
          <button type="button" data-testid="air-malta-move" disabled={!moveRow} onclick={maltaMove}>Move {count} (44.15)</button>
        </p>
      {/if}
      <p class="form">
        <select aria-label="Planes" data-testid="air-planes" bind:value={row}>
          <option value="">Planes…</option>
          {#each offered as r (r.key)}
            <option value={r.key}>{squadronName(r.s.id)} · {r.p.total} {r.p.name} at {r.p.facility} (range {r.p.range}, {r.p.fuelled} fuelled)</option>
          {/each}
        </select>
        <input type="number" min="1" max="18" aria-label="Number of planes" data-testid="air-count" bind:value={count} />
        <select aria-label="Mission" data-testid="air-kind" bind:value={kind}>
          {#each kinds as [value, words] (value)}<option {value}>{air.joint && value === "transport" ? "Fly troops to" : words}</option>{/each}
        </select>
        {#if kind === "transport" || kind === "airdrop"}
          <select aria-label="Unit carried" data-testid="air-unit" bind:value={unit}>
            <option value="">{air.joint ? "Unit…" : "Unit or supply…"}</option>
            {#each troops as p (p.id)}<option value={p.id}>{p.id}</option>{/each}
          </select>
        {/if}
        {#if kind === "supply" || kind === "supply-drop"}
          {#each ["fuel", "ammo", "stores", "water"] as const as what (what)}
            <label>{what === "ammo" ? "Ammunition" : what[0].toUpperCase() + what.slice(1)} <input type="number" min="0" data-testid="air-load-{what}" bind:value={load[what]} /></label>
          {/each}
        {/if}
        <label><input type="checkbox" data-testid="air-night" bind:checked={night} /> Night</label>
        {#if toFacility}
          <select aria-label="Facility" data-testid="air-facility" bind:value={facility}>
            <option value="">Facility…</option>
            {#each choices as f (f.id)}<option value={f.id}>{f.name}</option>{/each}
          </select>
        {:else if toBox}
          <select aria-label="Box" data-testid="air-box" bind:value={facility}>
            <option value="">Box…</option>
            {#each kind === "box-cap" ? ["tripoli", "tripolitania", "gabes", "tunis"] : ["tripoli", "tunis"] as id (id)}<option value={id}>{boxName(id)}</option>{/each}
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
      {#if fighters.length > 1}
        <details data-testid="air-pilots">
          <summary>Move a pilot (40.13: he sits out)</summary>
          <p class="form">
            <select aria-label="Pilot from" bind:value={pilotsFrom}>
              <option value="">From…</option>
              {#each fighters as s (s.id)}<option value={s.id}>{squadronName(s.id)}</option>{/each}
            </select>
            <select aria-label="Pilot to" bind:value={pilotsTo}>
              <option value="">To…</option>
              {#each fighters as s (s.id)}<option value={s.id}>{squadronName(s.id)}</option>{/each}
            </select>
            <button type="button" disabled={!pilotsFrom || !pilotsTo} onclick={movePilot}>Move the best pilot</button>
          </p>
        </details>
      {/if}
    {:else if step === "respond"}
      <p data-testid="air-contacts">Enemy missions over: {air.contacts.map((c) => `${c.hex} (${c.classes.join(", ")}${c.night ? "; night" : ""})`).join(", ") || "none seen"}</p>
      <ul>
        {#each air.intercepts as i, n (n)}
          <li><label><input type="checkbox" value={n} bind:group={intercepting} /> {squadronName(i.squadron)} meets the mission for {i.target} at {i.at}</label></li>
        {/each}
      </ul>
      <p class="form">
        <select aria-label="Scramble" data-testid="air-scramble" bind:value={scrambleRow}>
          <option value="">Scramble nothing</option>
          {#each rows.filter((r) => r.p.class === "fighter") as r (r.key)}
            <option value={r.key}>{squadronName(r.s.id)} · {r.p.name} at {r.p.facility}</option>
          {/each}
        </select>
        <input type="number" min="1" max="18" aria-label="Number scrambled" bind:value={count} />
        <select aria-label="Scramble to" bind:value={scrambleTo}>
          <option value="">To…</option>
          {#each contested as h (h)}<option value={h}>{h}</option>{/each}
        </select>
        {#if air.later}<label><input type="checkbox" data-testid="air-scramble-night" bind:checked={scrambleNight} /> Night fighters, against night bombers</label>{/if}
        </p>
      <button type="button" class="primary" data-testid="air-respond" onclick={respond}>Answer</button>
    {:else if step === "engage"}
      <ul>
        {#each [...new Set([...contested, ...air.flights.flatMap((f) => (f.side === side && f.hex ? [f.hex] : []))])] as h (h)}
          <li>
            <label><input type="checkbox" value={h} bind:group={fights} /> Fight over {h}</label>
            {#if attacking.has(h)}
              <span class="state">Your offensive patrol here attacks anyway.</span>
            {:else if contested.includes(h) && !fights.includes(h)}
              <span class="state">Unticked: if the enemy does not ask either, the missions at {h} may all be cancelled.</span>
            {/if}
          </li>
        {/each}
        <!-- 39.31: a mission that has fought is not offered. -->
        {#each air.flights.filter((f) => f.side === side && f.hex && !air.flights.some((g) => g.fought && g.side === side && g.squadron === f.squadron && g.hex === f.hex)) as f, n (n)}
          <li><label><input type="checkbox" value={`${f.squadron}|${f.hex}`} bind:group={aborting} /> Turn back {squadronName(f.squadron)}: {missionWords(f.mission)}</label></li>
        {/each}
      </ul>
      <button type="button" class="primary" data-testid="air-engage" onclick={engage}>Answer</button>
    {:else}
      <button type="button" class="primary" data-testid="air-maintain-all" onclick={() => send("maintain-all")}>Maintain all</button>
      <button type="button" data-testid="air-done" onclick={() => onorder("pass")}>Done</button>
    {/if}

    {#if !setUp && step !== "maintenance" && step !== "strategic" && step !== "convoy"}
      <details data-testid="air-tactics">
        <summary>Fighter tactics when you attack (45.2, 45.3)</summary>
        <p class="form">
          <label>Spare fighters
            <select data-testid="air-surplus" value={tactics.surplus} onchange={(e) => setTactics({ surplus: e.currentTarget.value as never })}>
              <option value="weakest">all on the weakest enemy fighter</option>
              <option value="strongest">all on the strongest</option>
              <option value="spread">spread evenly</option>
            </select>
          </label>
          <label>Against bombers and transports
            <select data-testid="air-screened" value={tactics.screened} onchange={(e) => setTactics({ screened: e.currentTarget.value as never })}>
              <option value="spread">spread over them</option>
              <option value="concentrate">all on the weakest</option>
              <option value="leave">leave them, after fighting fighters</option>
            </select>
          </label>
        </p>
      </details>
    {/if}
    {#if !setUp}
      <details data-testid="air-reinforcements">
        <summary>Reinforcements and withdrawals (34.8)</summary>
        <p class="form">
          <label>New aircraft land at
            <select data-testid="air-arrival-base" value={(side && air.arrival_base?.[side]) || ""} onchange={(e) => send({ "arrival-base": { facility: e.currentTarget.value || null } })}>
              <option value="">the engine's choice</option>
              {#each own as f (f.id)}<option value={f.id}>{f.name}</option>{/each}
            </select>
          </label>
        </p>
        <p class="form">
          <label>Call a ground crew to
            <select aria-label="Ground crew to" bind:value={crewTo}>
              <option value="">choose a base</option>
              {#each own as f (f.id)}<option value={f.id}>{f.name}</option>{/each}
            </select>
          </label>
          <button type="button" data-testid="air-call-sgsu" disabled={!crewTo} onclick={() => send({ "call-sgsu": { facility: crewTo } })}>Call</button>
        </p>
      {#if air.later && air.joint}
        <p class="form">
          <select aria-label="Ground crew" data-testid="air-crew-for-trucks" bind:value={crew}>
            <option value="">Ground crew…</option>
            {#each air.sgsus.filter((g) => g.side === side) as g (g.id)}<option value={g.id}>{g.id.split(":").pop()} at {g.facility}</option>{/each}
          </select>
          <select aria-label="Truck convoy" data-testid="air-crew-trucks" bind:value={trucks}>
            <option value="">Trucks…</option>
            {#each convoys as c (c.id)}<option value={c.id}>{c.id}</option>{/each}
          </select>
          <button type="button" data-testid="air-attach-trucks" disabled={!crew || !trucks} onclick={() => send({ "crew-trucks": { sgsu: crew, convoy: trucks, attach: true } })}>Attach (35.15)</button>
          <button type="button" data-testid="air-detach-trucks" disabled={!crew || !trucks} onclick={() => send({ "crew-trucks": { sgsu: crew, convoy: trucks, attach: false } })}>Detach</button>
        </p>
      {/if}
        {#if air.called.length > 0}
          <p data-testid="air-called">Ground crews due in the next Naval Convoy Arrival Phase: {air.called.map((id) => own.find((f) => f.id === id)?.name ?? id).join(", ")}.</p>
        {/if}
        {#if air.owed.length > 0}
          <p data-testid="air-owed">Still to be withdrawn when planes are in reach (34.85): {air.owed.map((o) => `${o.planes} ${o.role} aircraft`).join(", ")}.</p>
        {/if}
        {#if side === "cw"}
          <p>Squadrons to be withdrawn first when the chart next asks (34.85):</p>
          <ul>
            {#each squadrons as s (s.id)}
              <li>
                <label>
                  <input type="checkbox" checked={air.withdraw_named?.includes(s.id)} onchange={(e) => nominate(s.id, e.currentTarget.checked)} />
                  {squadronName(s.id)}: {[...new Set(s.planes.map((p) => p.name))].join(", ")}
                </label>
              </li>
            {/each}
          </ul>
        {/if}
      </details>
      <details data-testid="air-flak">
        <summary>Anti-aircraft ammunition (47.21)</summary>
        <p class="form">
          <label>{air.joint ? "Each dump and unit keeps at least" : "Each supply unit keeps at least"}
            <input
              data-testid="air-flak-reserve"
              type="number"
              min="0"
              value={flakReserve}
              onchange={(e) => send({ "flak-reserve": { ammo: Math.max(0, Math.floor(Number(e.currentTarget.value) || 0)) } })}
            />
          </label>
        </p>
        <p class="note">A gun unit spends 1 ammunition point to fire at a group of planes, and holds its fire without it.</p>
      </details>
    {/if}
    {#if !setUp && crews.length}
      <details data-testid="air-crews">
        <summary>Ground crews: when the enemy comes next to them (35.12)</summary>
        <ul>
          {#each crews as g (g.id)}
            <li data-sgsu={g.id}>
              {g.squadron ? squadronName(g.squadron) : g.id} at {g.hex}:
              <span class="state">{g.fallback === null ? "falls back to the nearest safety" : g.fallback === "hold" ? "holds where it is" : `falls back to ${g.fallback.to}`}</span>
              <span class="buttons">
                <button type="button" onclick={() => setFallback(g.id, "nearest")}>Nearest</button>
                <button type="button" onclick={() => setFallback(g.id, "hold")}>Hold</button>
                <button type="button" disabled={!hex} onclick={() => setFallback(g.id, "to")}>To {hex ?? "selected hex"}</button>
              </span>
            </li>
          {/each}
        </ul>
      </details>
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
  .warning {
    padding: 0.35rem 0.5rem;
    background: #fff3cd;
    border: 1px solid #b58900;
    border-radius: 3px;
  }
</style>
