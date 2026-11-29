async (page) => {
  const p = page.context().pages().find((x) => x.url().includes('strategyspace.beonedge.in'))
  const DIR = __DIR__
  return p.evaluate(async (DIR) => {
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
    const spreads = async (runId) => {
      const t = await j(`/api/v1/runs/${runId}/trades?limit=500`)
      const by = new Map()
      for (const x of t.items ?? []) {
        const key = `${x.entry_date} ${x.entry_ts}`
        const s = by.get(key) ?? { date: x.entry_date, ts: x.entry_ts, dte: x.dte, net: 0, legs: 0 }
        s.net += Number(BigInt(x.net_pnl_nano_paise) / 1000000n) / 1e5
        s.legs += 1
        by.set(key, s)
      }
      return [...by.values()]
    }
    const slot = (date, ts) => {
      const open = Date.parse(`${date}T09:15:00+05:30`)
      const i = Math.round((ts - open) / 300000) - 1
      return Math.min(Math.max(i, 0), 68)
    }
    const nulls = { 'NIFTY call': '01a225ac-2d82-75e1-a4a6-50acd5b15a46', 'NIFTY put': '01a225ac-310e-724a-aa6e-1dcaf72b7e87', 'SENSEX call': '01a225ac-3400-725d-9e3a-ec869c74e97f', 'SENSEX put': '01a225ac-37a2-73c8-b140-354065ed55c0' }
    const spikes = { 'NIFTY call': '01a2244a-8457-775a-bcd6-c18365068744', 'NIFTY put': '01a2244a-86a2-72d4-aac2-17c08cbc4eca', 'SENSEX call': '01a2244a-890f-7615-b8bd-f96205f2a72a', 'SENSEX put': '01a2244a-8b63-727d-b767-cb0b6d2c85ef' }
    let seed = 20261129
    const rand = () => {
      seed |= 0
      seed = (seed + 0x6d2b79f5) | 0
      let t = Math.imul(seed ^ (seed >>> 15), 1 | seed)
      t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296
    }
    const B = 9999
    const mean = (xs) => xs.reduce((a, b) => a + b, 0) / xs.length
    const test = (real, pools) => {
      const keep = real.map((r, i) => [r, pools[i]]).filter(([, pool]) => pool.length > 0)
      const observed = mean(keep.map(([r]) => r))
      const expected = mean(keep.map(([, pool]) => mean(pool)))
      let above = 0
      for (let b = 0; b < B; b += 1) {
        let sum = 0
        for (const [, pool] of keep) sum += pool[Math.floor(rand() * pool.length)]
        if (sum / keep.length >= observed) above += 1
      }
      return { n: keep.length, dropped: real.length - keep.length, observed: Math.round(observed), nullMean: Math.round(expected), p: Number(((1 + above) / (B + 1)).toFixed(4)), minPool: Math.min(...keep.map(([, pool]) => pool.length)) }
    }
    const out = { seed: 20261129, B, matrix: {}, tests: [] }
    for (const [name, id] of Object.entries(nulls)) {
      const underlying = name.split(' ')[0]
      const want = name.endsWith('put') ? 'd' : 'u'
      const trials = await allTrials(id)
      const cell = new Map()
      const dte = new Map()
      let legsOff = 0
      for (const tr of trials) {
        for (const s of await spreads(tr.run_id)) {
          if (s.legs !== 2) { legsOff += 1; continue }
          cell.set(`${s.date} ${slot(s.date, s.ts)}`, s.net)
          dte.set(s.date, s.dte)
        }
      }
      const days = [...dte.keys()].sort()
      const bySlot = []
      for (let i = 0; i < 69; i += 6) {
        const xs = days.map((d) => cell.get(`${d} ${i}`)).filter((x) => x !== undefined)
        bySlot.push([i, xs.length, Math.round(mean(xs)), xs.filter((x) => x > 0).length])
      }
      const all = [...cell.values()]
      out.matrix[name] = { trials: trials.length, days: days.length, cells: cell.size, legsOff, mean: Math.round(mean(all)), won: all.filter((x) => x > 0).length, bySlot }
      const pool = (s, i, needDte, needDir) => days.filter((d) => (!needDte || dte.get(d) === s.dte) && (!needDir || (DIR[underlying][d] ?? '')[i] === want)).map((d) => cell.get(`${d} ${i}`)).filter((x) => x !== undefined)
      const sw = await allTrials(spikes[name])
      for (const tr of sw.sort((a, b) => a.parameters.k - b.parameters.k)) {
        const real = (await spreads(tr.run_id)).filter((s) => s.legs === 2)
        const slots = real.map((s) => slot(s.date, s.ts))
        const nets = real.map((s) => s.net)
        out.tests.push({
          name,
          k: tr.parameters.k,
          spreads: real.length,
          won: nets.filter((x) => x > 0).length,
          timeDte: test(nets, real.map((s, n) => pool(s, slots[n], true, false))),
          time: test(nets, real.map((s, n) => pool(s, slots[n], false, false))),
          timeDteDir: test(nets, real.map((s, n) => pool(s, slots[n], true, true))),
        })
      }
    }
    return out
  }, DIR)
}
