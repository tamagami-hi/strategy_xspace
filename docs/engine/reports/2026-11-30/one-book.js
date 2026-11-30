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
      return [...by.values()].filter((s) => s.legs === 2)
    }
    const slot = (date, ts) => {
      const open = Date.parse(`${date}T09:15:00+05:30`)
      const i = Math.round((ts - open) / 300000) - 1
      return Math.min(Math.max(i, 0), 68)
    }
    const nulls = { 'NIFTY call': '01a225ac-2d82-75e1-a4a6-50acd5b15a46', 'NIFTY put': '01a225ac-310e-724a-aa6e-1dcaf72b7e87', 'SENSEX call': '01a225ac-3400-725d-9e3a-ec869c74e97f', 'SENSEX put': '01a225ac-37a2-73c8-b140-354065ed55c0' }
    const spikes = { 'NIFTY call': '01a2244a-8457-775a-bcd6-c18365068744', 'NIFTY put': '01a2244a-86a2-72d4-aac2-17c08cbc4eca', 'SENSEX call': '01a2244a-890f-7615-b8bd-f96205f2a72a', 'SENSEX put': '01a2244a-8b63-727d-b767-cb0b6d2c85ef' }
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
    const mean = (xs) => xs.reduce((a, b) => a + b, 0) / xs.length
    const sd = (xs) => { const m = mean(xs); return Math.sqrt(xs.reduce((a, b) => a + (b - m) ** 2, 0) / (xs.length - 1)) }
    const test = (items) => {
      const keep = items.filter((x) => x.pool.length > 0)
      if (keep.length === 0) return { n: 0 }
      const real = keep.map((x) => x.net)
      const observed = mean(real)
      const expected = mean(keep.map((x) => mean(x.pool)))
      let above = 0
      for (let b = 0; b < B; b += 1) {
        let sum = 0
        for (const x of keep) sum += x.pool[Math.floor(rand() * x.pool.length)]
        if (sum / keep.length >= observed) above += 1
      }
      return {
        n: keep.length,
        dropped: items.length - keep.length,
        won: real.filter((x) => x > 0).length,
        total: Math.round(real.reduce((a, b) => a + b, 0)),
        mean: Math.round(observed),
        sd: keep.length > 1 ? Math.round(sd(real)) : null,
        worst: Math.round(Math.min(...real)),
        nullMean: Math.round(expected),
        excess: Math.round(observed - expected),
        p: Number(((1 + above) / (B + 1)).toFixed(4)),
      }
    }
    const cells = {}
    const dteOf = {}
    for (const [name, id] of Object.entries(nulls)) {
      const cell = new Map()
      for (const tr of await allTrials(id)) {
        for (const s of await spreads(tr.run_id)) {
          cell.set(`${s.date} ${slot(s.date, s.ts)}`, s.net)
          dteOf[`${name.split(' ')[0]} ${s.date}`] = s.dte
        }
      }
      cells[name] = cell
    }
    const days = (u) => Object.keys(dteOf).filter((k) => k.startsWith(`${u} `)).map((k) => k.slice(u.length + 1)).sort()
    const pool = (u, side, i, dte) => days(u).filter((d) => dteOf[`${u} ${d}`] === dte).map((d) => cells[`${u} ${side}`].get(`${d} ${i}`)).filter((x) => x !== undefined)
    const spikeTrades = {}
    for (const [name, id] of Object.entries(spikes)) {
      spikeTrades[name] = {}
      for (const tr of await allTrials(id)) spikeTrades[name][tr.parameters.k] = await spreads(tr.run_id)
    }
    const item = (u, side, s, net) => ({ date: s.date, ts: s.ts, dte: s.dte, side, net, pool: pool(u, side, slot(s.date, s.ts), s.dte) })
    const firstEachDay = (xs) => {
      const by = new Map()
      for (const x of xs.sort((a, b) => a.ts - b.ts)) if (!by.has(x.date)) by.set(x.date, x)
      return [...by.values()]
    }
    const split = (xs) => ({ all: test(xs), earlier: test(xs.filter((x) => x.date < LATER)), later: test(xs.filter((x) => x.date >= LATER)) })
    const out = { seed: 20261130, B, later: LATER, books: [] }
    for (const u of ['NIFTY', 'SENSEX']) {
      for (const k of [2, 3, 4, 5]) {
        const puts = (spikeTrades[`${u} put`][k] ?? []).map((s) => item(u, 'put', s, s.net))
        const calls = (spikeTrades[`${u} call`][k] ?? []).map((s) => item(u, 'call', s, s.net))
        const callsAsPuts = (spikeTrades[`${u} call`][k] ?? []).map((s) => item(u, 'put', s, cells[`${u} put`].get(`${s.date} ${slot(s.date, s.ts)}`))).filter((x) => x.net !== undefined)
        const bothDays = new Set(puts.map((x) => x.date).filter((d) => calls.some((c) => c.date === d))).size
        const books = {
          'put only': puts,
          'put only, no expiry': puts.filter((x) => x.dte !== 0),
          'call only': calls,
          'both sides, first spike of the day': firstEachDay([...puts, ...calls]),
          'both sides, no expiry': firstEachDay([...puts, ...calls]).filter((x) => x.dte !== 0),
          'put on every spike, first of the day': firstEachDay([...puts, ...callsAsPuts]),
          'put on every spike, no expiry': firstEachDay([...puts, ...callsAsPuts]).filter((x) => x.dte !== 0),
        }
        for (const [book, xs] of Object.entries(books)) out.books.push({ u, k, book, bothDays, ...split(xs) })
      }
    }
    return out
  })
}
