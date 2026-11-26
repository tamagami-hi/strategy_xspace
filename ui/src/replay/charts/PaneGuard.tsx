import { Component, type ReactNode } from 'react'
import styles from '../../styles/replayCharts.module.css'

interface GuardProps {
  name: string
  reset: string
  children: ReactNode
}

interface GuardState {
  failure: string | null
  reset: string
}

export class PaneGuard extends Component<GuardProps, GuardState> {
  state: GuardState = { failure: null, reset: this.props.reset }

  static getDerivedStateFromError(error: unknown): Partial<GuardState> {
    return { failure: error instanceof Error ? error.message : String(error) }
  }

  static getDerivedStateFromProps(props: GuardProps, state: GuardState): Partial<GuardState> | null {
    return props.reset === state.reset ? null : { failure: null, reset: props.reset }
  }

  render() {
    const { failure } = this.state
    if (failure === null) {
      return this.props.children
    }
    const label = `Chart ${this.props.name}`
    return (
      <section className={`${styles.pane} ${styles.failed}`} aria-label={label}>
        <p role="alert">
          {label} could not be drawn: {failure}
        </p>
        <button type="button" onClick={() => this.setState({ failure: null })}>
          Draw it again
        </button>
      </section>
    )
  }
}
