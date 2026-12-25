import { Card } from '../../components/Card'
import { useKept } from '../../pages/shell/kept'
import styles from '../../styles/results.module.css'
import tabs from '../../styles/runTabs.module.css'
import { AttributionGroup, type AttributionView } from '../AttributionGroup'
import { SuiteNote, inSuite, useSuite } from '../Suite'
import type { ViewCharts } from '../ChartCard'
import { QuestionCard } from './QuestionCard'
import { QUESTIONS, QUESTION_GROUPS, type Question, isAsked } from './questions'

export function WorksTab({
  run,
  view,
  charts,
  attribution,
}: {
  run: string
  view: string
  charts: ViewCharts
  attribution: AttributionView
}) {
  const suite = useSuite(charts)
  const [key, setKey] = useKept<string>(`run:${run}:works`, 'dte')
  const asked = (question: Question) => isAsked(question, (name) => inSuite(name, suite.figures) !== null)
  const question = QUESTIONS.find((each) => each.key === key && asked(each)) ?? QUESTIONS[0]
  return (
    <section aria-label="When it works" className={styles.section}>
      <Card title="Split the trades by" description="Pick a question. The answer is below it, counted by whole trade.">
        {QUESTION_GROUPS.map((group) => (
          <div key={group.name} role="group" aria-label={group.name} className={tabs.questions}>
            <span>{group.name}</span>
            {group.questions.filter(asked).map((each) => (
              <button
                key={each.key}
                type="button"
                aria-pressed={each.key === question.key}
                onClick={() => setKey(each.key)}
              >
                {each.name}
              </button>
            ))}
          </div>
        ))}
        <SuiteNote charts={charts} suite={suite} what="More questions come" />
      </Card>
      <QuestionCard run={run} view={view} question={question} suite={suite} />
      <AttributionGroup {...attribution} />
    </section>
  )
}
