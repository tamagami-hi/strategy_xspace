import { useMemo, useState } from 'react'
import { useSurface } from '../../api/queries/sweeps'
import type { Axes, Surface, Sweep } from '../../api/types/sweeps'
import { Choose } from '../../builder/fields'
import { type Figure, PlotlyFigure } from '../../charts/PlotlyFigure'
import { valueText } from '../../results/Tiles'
import styles from '../../styles/runs.module.css'
import { OBJECTIVES, objectiveOf } from './objectives'
import { parametersText } from './trialText'

const PAISE_PER_RUPEE = 100

function surfaceFigure(surface: Surface, label: string): Figure {
  const paise = surface.unit === 'paise'
  const shown = (value: number | null) => (value !== null && paise ? value / PAISE_PER_RUPEE : value)
  const text = (value: number | null) => (value === null ? '' : valueText({ value, n: 0, unit: surface.unit }))
  const axis = (name: string) => ({ title: { text: name }, type: 'category' })
  return {
    data: [
      {
        type: 'heatmap',
        x: surface.x.values,
        y: surface.y.values,
        z: surface.z.map((row) => row.map(shown)),
        text: surface.z.map((row) => row.map(text)),
        hovertemplate: `${surface.x.name} %{x}<br>${surface.y.name} %{y}<br>%{text}<extra></extra>`,
        hoverongaps: false,
        colorbar: { title: { text: paise ? `${label}, ₹` : label } },
      },
    ],
    layout: { xaxis: axis(surface.x.name), yaxis: axis(surface.y.name) },
  }
}

function Heatmap({ id, axes }: { id: string; axes: Axes }) {
  const surface = useSurface(id, axes)
  const label = objectiveOf(axes.metric)?.label ?? axes.metric
  const figure = useMemo(() => surface.data && surfaceFigure(surface.data, label), [surface.data, label])
  if (axes.x === axes.y) {
    return <p className={styles.note}>Choose two different parameters</p>
  }
  if (surface.isError) {
    return (
      <p role="alert" className={styles.problem}>
        {surface.error.message}
      </p>
    )
  }
  if (!figure || !surface.data) {
    return <p className={styles.note}>Reading the surface…</p>
  }
  return (
    <>
      <PlotlyFigure label={`${label} by ${axes.x} and ${axes.y}`} figure={figure} />
      <p className={styles.note}>Others fixed at the best trial: {parametersText(surface.data.fixed) || 'none'}</p>
    </>
  )
}

export function SurfaceSection({ sweep }: { sweep: Sweep }) {
  const names = Object.keys(sweep.parameters).filter((name) => sweep.parameters[name].length > 1)
  const [axes, setAxes] = useState<Axes>({ x: names[0] ?? '', y: names[1] ?? '', metric: sweep.objective })
  const choices = names.map((name) => [name, name] as const)
  const metrics = OBJECTIVES.map((each) => [each.key, each.label] as const)
  return (
    <section className={styles.group} aria-label="The parameter heatmap">
      <h3>The parameter heatmap</h3>
      {names.length < 2 ? (
        <p className={styles.note}>A heatmap needs two parameters that vary</p>
      ) : (
        <>
          <div className={styles.fields}>
            <Choose label="Across" value={axes.x} options={choices} onChange={(x) => setAxes({ ...axes, x })} />
            <Choose label="Down" value={axes.y} options={choices} onChange={(y) => setAxes({ ...axes, y })} />
            <Choose label="Metric" value={axes.metric} options={metrics} onChange={(metric) => setAxes({ ...axes, metric })} />
          </div>
          <Heatmap id={sweep.id} axes={axes} />
        </>
      )}
    </section>
  )
}
