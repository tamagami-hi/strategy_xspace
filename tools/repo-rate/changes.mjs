import { decisionsBetween } from './mpc.mjs';

export const BASIS = { mpcDecision: 'mpc_decision', unknownDate: 'unknown_date' };

export function mergeWeeks(files) {
  const byWeek = new Map();
  const conflicts = [];
  for (const { sha256, weeks } of files) {
    for (const { week_ended, policy_repo_pct } of weeks) {
      const held = byWeek.get(week_ended);
      if (!held) byWeek.set(week_ended, { week_ended, policy_repo_pct, sha256 });
      else if (held.policy_repo_pct !== policy_repo_pct) {
        conflicts.push({ week_ended, first: held, second: { policy_repo_pct, sha256 } });
      }
    }
  }
  const series = [...byWeek.values()].sort((a, b) => a.week_ended.localeCompare(b.week_ended));
  return { series, conflicts };
}

function change(before, after, decisions) {
  const between = decisionsBetween(decisions, before.week_ended, after.week_ended);
  const dated = between.length === 1;
  return {
    rate_pct: after.policy_repo_pct,
    effective_from: dated ? between[0].date : null,
    basis: dated ? BASIS.mpcDecision : BASIS.unknownDate,
    evidence: {
      previous_pct: before.policy_repo_pct,
      last_week_before: { week_ended: before.week_ended, sha256: before.sha256 },
      first_week_at_rate: { week_ended: after.week_ended, sha256: after.sha256 },
      mpc_decisions_between: between.map((decision) => decision.date),
      mpc_source: dated ? between[0].source : null,
    },
  };
}

export const findChanges = (series, decisions) =>
  series
    .slice(1)
    .map((after, index) => [series[index], after])
    .filter(([before, after]) => before.policy_repo_pct !== after.policy_repo_pct)
    .map(([before, after]) => change(before, after, decisions));

const percent = (value) => `${value.toFixed(2)}%`;

export function describeChange({ rate_pct, effective_from, evidence }) {
  if (effective_from) return `${percent(rate_pct)} from ${effective_from}, the MPC decision`;
  const weeks = `between the weeks ended ${evidence.last_week_before.week_ended} and ${evidence.first_week_at_rate.week_ended}`;
  const reason =
    evidence.mpc_decisions_between.length === 0
      ? `no MPC decision date in mpc-dates.json lies ${weeks}: an off-cycle move, or a date missing from the list`
      : `${evidence.mpc_decisions_between.length} MPC decision dates lie ${weeks} (${evidence.mpc_decisions_between.join(', ')}), so the weeks between are missing`;
  return `${percent(evidence.previous_pct)} to ${percent(rate_pct)}: ${reason}; enter this row by hand`;
}

export const describeConflict = ({ week_ended, first, second }) =>
  `the week ended ${week_ended} reads ${percent(first.policy_repo_pct)} in ${first.sha256} and ` +
  `${percent(second.policy_repo_pct)} in ${second.sha256}: RBI revised it, so check it and enter the rows by hand`;
