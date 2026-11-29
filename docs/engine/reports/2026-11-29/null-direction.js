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
    const grid = []
    for (let m = 5; m <= 345; m += 5) grid.push(m * 60)
    const out = { NIFTY: {}, SENSEX: {}, skipped: [] }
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
          const s = await j(`/api/v1/replays/${o.replay_id}/series?of=spot`)
          const known = []
          s.after.forEach((a, i) => {
            const sec = Math.round((s.from_ts + a * 1000 - open) / 1000)
            if (s.value[i] !== null) known.push([sec, s.value[i]])
          })
          known.sort((x, y) => x[0] - y[0])
          const at = (sec) => {
            let lo = 0
            let hi = known.length - 1
            let best = null
            while (lo <= hi) {
              const mid = (lo + hi) >> 1
              if (known[mid][0] <= sec) { best = known[mid][1]; lo = mid + 1 } else { hi = mid - 1 }
            }
            return best
          }
          out[underlying][D] = grid.map((g) => {
            if (g - 900 < 0) return '?'
            const now = at(g)
            const then = at(g - 900)
            if (now === null || then === null) return '?'
            return now > then ? 'u' : now < then ? 'd' : '='
          }).join('')
        } finally {
          await fetch(`/api/v1/replays/${o.replay_id}`, { method: 'DELETE', headers: { 'X-SSP-CSRF': csrf } })
        }
      }
    }
    return out
  })
}
