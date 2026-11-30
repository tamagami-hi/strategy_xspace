async (page) => {
  const p = page.context().pages().find((x) => x.url().includes('strategyspace.beonedge.in'))
  return p.evaluate(async () => {
    const j = async (u) => {
      for (let i = 0; i < 40; i += 1) {
        const r = await fetch(u)
        if (r.status === 429) { await new Promise((ok) => setTimeout(ok, 1500)); continue }
        if (!r.ok) throw new Error(`${u} ${r.status}`)
        return r.json()
      }
      throw new Error('429s')
    }
    const allTrials = async (id) => {
      const items = []
      let cursor = null
      for (let i = 0; i < 20; i += 1) {
        const page = await j(`/api/v1/sweeps/${id}/trials?limit=100${cursor ? `&cursor=${encodeURIComponent(cursor)}` : ''}`)
        items.push(...(page.items ?? []))
        cursor = page.next_cursor ?? page.cursor ?? null
        if (!cursor) break
      }
      return items
    }
    const CLOSE = (date) => Date.parse(`${date}T15:15:00+05:30`)
    const spreads = async (runId) => {
      const t = await j(`/api/v1/runs/${runId}/trades?limit=500`)
      const by = new Map()
      for (const x of t.items ?? []) {
        const key = `${x.entry_date} ${x.entry_ts}`
        const s = by.get(key) ?? { date: x.entry_date, ts: x.entry_ts, dte: x.dte, net: 0, legs: 0, exit: 0 }
        s.net += Number(BigInt(x.net_pnl_nano_paise) / 1000000n) / 1e5
        s.legs += 1
        s.exit = Math.max(s.exit, Number(x.exit_ts ?? 0))
        by.set(key, s)
      }
      return [...by.values()].filter((s) => s.legs === 2)
    }
    const slot15 = (date, ts) => {
      const first = Date.parse(`${date}T09:20:00+05:30`)
      return Math.min(Math.max(Math.round((ts - first) / 900000), 0), 22)
    }
    const S = { trail: '01a22ad2-f0ec-720f-b43d-6a0b98e0c0a1', tier: '01a22ad3-003a-75cb-80ef-4f9741e6c649', stop: '01a22ad3-1214-7274-8410-45a9d6dcaef2' }
    const N = { trail: '01a22ad2-f864-7093-bc35-66f4da70b680', tier: '01a22ad3-08c1-70d8-b848-c1666c931baa', stop: '01a22ad3-1abd-761f-bad9-63366ff8b604' }
    const SPIKE_CONTROL = '01a2244a-86a2-72d4-aac2-17c08cbc4eca'
    const NULL_CONTROL = '01a225ac-310e-724a-aa6e-1dcaf72b7e87'
    const LATER = '2026-11-16'
    let seed = 20261130
    const rand = () => {
      seed |= 0
      seed = (seed + 0x6d2b79f5) | 0
      let t = Math.imul(seed ^ (seed >>> 15), 1 | seed)
      t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296
    }
    const B = 9999
    const mean = (xs) => (xs.length ? xs.reduce((a, b) => a + b, 0) / xs.length : null)
    const sd = (xs) => { if (xs.length < 2) return null; const m = mean(xs); return Math.sqrt(xs.reduce((a, b) => a + (b - m) ** 2, 0) / (xs.length - 1)) }
    const r = (x) => (x === null ? null : Math.round(x))
    const describe = (xs) => ({ n: xs.length, mean: r(mean(xs.map((x) => x.net))), sd: r(sd(xs.map((x) => x.net))), worst: r(Math.min(...xs.map((x) => x.net))), won: xs.filter((x) => x.net > 0).length, early: xs.filter((x) => x.exit && x.exit < CLOSE(x.date) - 1000).length, delta: r(mean(xs.map((x) => x.net - x.base))) })
    const control = (await allTrials(SPIKE_CONTROL)).find((t) => t.parameters.k === 3)
    const spikeBase = new Map((await spreads(control.run_id)).map((s) => [s.date, s]))
    const nullBase = new Map()
    for (const tr of await allTrials(NULL_CONTROL)) {
      for (const s of await spreads(tr.run_id)) nullBase.set(`${s.date} ${tr.parameters.entry_time}`, s)
    }
    const armName = (key, params) => `${key} ${Object.entries(params).filter(([k]) => k !== 'entry_time' && k !== 'k').map(([k, v]) => `${k}=${v}`).join(' ')}`
    const spikeArms = {}
    const unpaired = []
    for (const [key, id] of Object.entries(S)) {
      for (const tr of await allTrials(id)) {
        const name = armName(key, tr.parameters)
        spikeArms[name] = []
        for (const s of await spreads(tr.run_id)) {
          const b = spikeBase.get(s.date)
          if (!b || b.ts !== s.ts) { unpaired.push({ name, date: s.date }); continue }
          spikeArms[name].push({ ...s, base: b.net })
        }
      }
    }
    const nullArms = {}
    for (const [key, id] of Object.entries(N)) {
      for (const tr of await allTrials(id)) {
        const name = armName(key, tr.parameters)
        nullArms[name] = nullArms[name] ?? []
        for (const s of await spreads(tr.run_id)) {
          const b = nullBase.get(`${s.date} ${tr.parameters.entry_time}`)
          if (!b) { unpaired.push({ name, date: s.date, time: tr.parameters.entry_time }); continue }
          nullArms[name].push({ ...s, base: b.net, slot: slot15(s.date, s.ts) })
        }
      }
    }
    const spikeBaseAll = [...spikeBase.values()].map((s) => ({ ...s, base: s.net }))
    const out = { seed: 20261130, B, later: LATER, control: { spike: describe(spikeBaseAll), spikeEarlier: describe(spikeBaseAll.filter((x) => x.date < LATER)), spikeLater: describe(spikeBaseAll.filter((x) => x.date >= LATER)) }, unpaired: unpaired.length, unpairedSample: unpaired.slice(0, 5), arms: [] }
    for (const [name, xs] of Object.entries(spikeArms)) {
      const nulls = nullArms[name] ?? []
      const pools = xs.map((x) => nulls.filter((nx) => nx.slot === slot15(x.date, x.ts) && nx.dte === x.dte).map((nx) => nx.net - nx.base))
      const keep = xs.map((x, i) => [x.net - x.base, pools[i]]).filter(([, pool]) => pool.length > 0)
      const observed = mean(keep.map(([d]) => d))
      let above = 0
      for (let b = 0; b < B; b += 1) {
        let sum = 0
        for (const [, pool] of keep) sum += pool[Math.floor(rand() * pool.length)]
        if (sum / keep.length >= observed) above += 1
      }
      out.arms.push({
        name,
        spike: describe(xs),
        spikeEarlier: describe(xs.filter((x) => x.date < LATER)),
        spikeLater: describe(xs.filter((x) => x.date >= LATER)),
        random: describe(nulls),
        helpsSpikeMore: { n: keep.length, spikeDelta: r(observed), randomDelta: r(mean(keep.map(([, pool]) => mean(pool)))), p: Number(((1 + above) / (B + 1)).toFixed(4)) },
      })
    }
    return out
  })
}
