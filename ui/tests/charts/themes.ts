import type { ChartTheme } from '../../src/charts/chartTheme'

const shades = (prefix: string, count: number) =>
  Array.from({ length: count }, (_, at) => `#${prefix}${String(at + 1).padStart(6 - prefix.length, '0')}`)

export const THEME: ChartTheme = {
  text: '#0f1720',
  soft: '#374151',
  muted: '#5b6474',
  grid: '#e2e6eb',
  axis: '#cbd2da',
  surface: '#ffffff',
  accent: '#0b6b53',
  gain: '#43957b',
  loss: '#b42318',
  lossTint: '#fdeceb',
  series: shades('a', 8),
  sequential: shades('b', 7),
  diverging: ['#b42318', '#c00002', '#c00003', '#e3e7ec', '#c00005', '#c00006', '#43957b'],
  closest: shades('c1', 10),
  body: "'Inter', sans-serif",
  mono: "'IBM Plex Mono', monospace",
}

export const OTHER_THEME: ChartTheme = {
  ...THEME,
  text: '#e6eaf0',
  muted: '#9aa4b2',
  surface: '#12161b',
  gain: '#1de38f',
  loss: '#f83c5c',
  lossTint: '#2d1715',
  series: shades('d', 8),
  sequential: shades('e', 7),
  diverging: ['#f83c5c', '#f00002', '#f00003', '#2e3640', '#f00005', '#f00006', '#1de38f'],
  closest: shades('f1', 10),
}
