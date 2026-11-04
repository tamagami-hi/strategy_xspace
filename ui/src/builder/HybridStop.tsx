import styles from '../styles/builder.module.css'
import type { Draft } from './draft'
import { Choose, Numeric } from './fields'
import type { FormProps } from './TimingSection'

const PATH = '/overall_risk/hybrid_stop_loss'

const MODES = [
  ['none', 'none'],
  ['protect_profit', 'protect profit'],
  ['cut_loss', 'cut loss'],
] as const

const WHAT_IT_DOES: Record<Exclude<Draft['hybridMode'], 'none'>, string> = {
  protect_profit: 'Holds the base stop until the combined premium has fallen by the activation percentage, then the hard stop.',
  cut_loss:
    'The hard stop holds from the start. Once the premium has risen by the activation percentage, a stop of the base level less (rise − activation) × the scaling factor applies.',
}

export function HybridStop({ draft, update }: Pick<FormProps, 'draft' | 'update'>) {
  const { hybridMode: mode } = draft
  return (
    <>
      <div className={styles.row}>
        <Choose label="Hybrid stop" value={mode} options={MODES} onChange={(hybridMode) => update({ hybridMode })} path={`${PATH}/mode`} />
        {mode !== 'none' && (
          <>
            <Numeric
              label="Activation, % of combined premium"
              value={draft.hybridActivation}
              onChange={(hybridActivation) => update({ hybridActivation })}
              path={`${PATH}/activation_decay_percent`}
            />
            <Numeric
              label="Base stop, ₹ of combined premium"
              value={draft.hybridBase}
              onChange={(hybridBase) => update({ hybridBase })}
              path={`${PATH}/base_sl`}
            />
            <Numeric
              label="Hard stop, ₹ of combined premium"
              value={draft.hybridHard}
              onChange={(hybridHard) => update({ hybridHard })}
              path={`${PATH}/hard_sl`}
            />
            {mode === 'cut_loss' && (
              <Numeric
                label="Scaling, ₹ of premium per point of rise"
                value={draft.hybridScaling}
                onChange={(hybridScaling) => update({ hybridScaling })}
                path={`${PATH}/scaling_factor`}
              />
            )}
            <label>
              <input
                type="checkbox"
                checked={draft.hybridTrail}
                onChange={(event) => update({ hybridTrail: event.target.checked })}
              />
              Trail the premium
            </label>
            {draft.hybridTrail && (
              <Numeric
                label="Trail distance, ₹ above the premium"
                value={draft.hybridTrailDistance}
                onChange={(hybridTrailDistance) => update({ hybridTrailDistance })}
                path={`${PATH}/trail_distance_paise`}
              />
            )}
          </>
        )}
      </div>
      {mode !== 'none' && <p className={styles.note}>{WHAT_IT_DOES[mode]}</p>}
    </>
  )
}
