import { describe, expect, it } from 'vitest'
import { figureGroups } from '../../../src/pages/sweeps/sweepFigures'

const PARAMETERS = ['entry.time', 'sl_pct']

function titles(figures: string[], walkForward = false) {
  return figureGroups(figures, PARAMETERS, walkForward).map((group) => [group.title, group.figures.map((figure) => figure.title)])
}

describe("the sweep's figures, read", () => {
  it('names the walk-forward figures and puts them first', () => {
    expect(titles(['pbo_scatter', 'walk_forward_equity', 'walk_forward_parameters', 'walk_forward_scatter'], true)).toEqual([
      ['Walk-forward', ['Stitched out-of-sample equity', 'The parameters chosen in each window', 'In sample against out of sample']],
      ['Overfitting', ['The chosen trial in and out of sample']],
    ])
  })

  it("names each window's plateau map by its window, in the walk-forward group", () => {
    expect(titles(['walk_forward_equity', 'walk_forward_plateau_0', 'walk_forward_plateau_1'], true)).toEqual([
      [
        'Walk-forward',
        [
          'Stitched out-of-sample equity',
          'The objective over the grid in sample, window 0',
          'The objective over the grid in sample, window 1',
        ],
      ],
    ])
  })

  it('keeps the walk-forward group for its purge reading when the worker drew none of its figures', () => {
    const [group] = figureGroups([], PARAMETERS, true)
    expect(group).toEqual({ title: 'Walk-forward', about: expect.any(String), figures: [] })
    expect(figureGroups([], PARAMETERS, false)).toEqual([])
  })

  it("names each window's overfitting figures by their window", () => {
    expect(titles(['pbo_logit_histogram_0', 'cpcv_paths_histogram_1', 'pbo_logit_histogram'])).toEqual([
      [
        'Overfitting',
        ["The logit of the chosen trial's rank, window 0", 'CPCV out-of-sample paths, window 1', "The logit of the chosen trial's rank"],
      ],
    ])
  })

  it('reads a parameter by its own name, though the worker wrote it safe', () => {
    expect(titles(['sweep_stability_entry_time', 'sweep_heatmap_entry_time_sl_pct'])).toEqual([
      ['Around the best trial', ['entry.time around the best trial']],
      ['Parameter pairs', ['entry.time and sl_pct']],
    ])
    const [[stability], [pair]] = figureGroups(['sweep_stability_sl_pct', 'sweep_heatmap_sl_pct_entry_time'], PARAMETERS, false).map(
      (group) => group.figures,
    )
    expect(stability.line).toBe("The objective at each value of sl_pct, the other parameters held at the best trial's values.")
    expect(pair.line).toBe("The objective across sl_pct and down entry.time, the other parameters held at the best trial's values.")
  })

  it('keeps a parameter figure it cannot match, by what follows its prefix', () => {
    expect(titles(['sweep_stability_lots', 'sweep_heatmap_lots_qty'])).toEqual([
      ['Around the best trial', ['lots around the best trial']],
      ['Parameter pairs', ['lots_qty']],
    ])
  })

  it("falls back to the run's readable labels, then to the figure's own name", () => {
    expect(titles(['charts_equity', 'pbo', 'pbo_scatter_x'])).toEqual([['Other figures', ['Equity', 'pbo', 'pbo_scatter_x']]])
  })
})
