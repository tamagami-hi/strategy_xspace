async (page) => {
  const p = page.context().pages().find((x) => x.url().includes('strategyspace.beonedge.in'))
  return p.evaluate(async () => {
    const me = await (await fetch('/api/v1/auth/me')).json()
    const csrf = me.csrf_token
    const j = async (u) => {
      for (let i = 0; i < 20; i += 1) {
        const r = await fetch(u)
        if (r.status === 429) { await new Promise((ok) => setTimeout(ok, 1500)); continue }
        if (!r.ok) throw new Error(`${u} ${r.status}`)
        return r.json()
      }
      throw new Error('429s')
    }
    const dates = []
    for (let t = Date.parse('2026-10-12T00:00:00Z'); t <= Date.parse('2026-11-27T00:00:00Z'); t += 86400000) {
      const d = new Date(t)
      if (d.getUTCDay() !== 0 && d.getUTCDay() !== 6) dates.push(d.toISOString().slice(0, 10))
    }
    const MINUTES = 375
    const FIRST = 5
    const LAST = 345
    const WINDOW = 15
    const RISES = [0.03, 0.05, 0.08]
    const minuteCloses = (s, open) => {
      const known = []
      s.after.forEach((a, i) => {
        if (s.value[i] !== null) known.push([Math.round((s.from_ts + a * 1000 - open) / 1000), s.value[i]])
      })
      known.sort((x, y) => x[0] - y[0])
      const out = []
      let k = 0
      let last = null
      for (let m = 0; m < MINUTES; m += 1) {
        const end = (m + 1) * 60 - 1
        while (k < known.length && known[k][0] <= end) { last = known[k][1]; k += 1 }
        out.push(last)
      }
      return out
    }
    const out = { rises: RISES, days: {}, events: [], skipped: [] }
    for (const underlying of ['NIFTY', 'SENSEX']) {
      for (const D of dates) {
        let opened = null
        for (let i = 0; i < 10; i += 1) {
          opened = await fetch('/api/v1/replays', { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-SSP-CSRF': csrf }, body: JSON.stringify({ date: D, underlying }) })
          if (opened.status !== 429) break
          await new Promise((ok) => setTimeout(ok, 2000))
        }
        if (!opened.ok) { out.skipped.push(`${underlying} ${D} ${opened.status}`); continue }
        const o = await opened.json()
        try {
          const open = Date.parse(`${D}T09:15:00+05:30`)
          const read = async (of) => minuteCloses(await j(`/api/v1/replays/${o.replay_id}/series?of=${of}`), open)
          const straddle = await read('atm_straddle')
          const vwap = await read('atm_straddle_vwap')
          const spot = await read('spot')
          const count = {}
          for (const rise of RISES) {
            let before = false
            let n = 0
            for (let m = 1; m <= LAST; m += 1) {
              const window = straddle.slice(Math.max(0, m - WINDOW + 1), m + 1).filter((x) => x !== null && x > 0)
              const now = straddle[m]
              const ok = now !== null && window.length > 0 && vwap[m] !== null && now / Math.min(...window) - 1 >= rise && now > vwap[m]
              if (ok && !before && m >= FIRST) {
                const back = m - WINDOW >= 0 ? spot[m - WINDOW] : null
                const dir = back === null || spot[m] === null ? '?' : spot[m] > back ? 'u' : spot[m] < back ? 'd' : '='
                out.events.push([underlying, D, m, rise, dir, Number((100 * (now / Math.min(...window) - 1)).toFixed(2))])
                n += 1
              }
              before = ok
            }
            count[rise] = n
          }
          const aboveMinutes = straddle.filter((x, m) => x !== null && vwap[m] !== null && x > vwap[m]).length
          out.days[`${underlying} ${D}`] = { count, aboveMinutes, known: straddle.filter((x) => x !== null).length }
        } finally {
          await fetch(`/api/v1/replays/${o.replay_id}`, { method: 'DELETE', headers: { 'X-SSP-CSRF': csrf } })
        }
      }
    }
    return out
  })
}
