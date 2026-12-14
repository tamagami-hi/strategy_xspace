# Round 10: the local review of row 48 and its fixes

The local session's review of the cloud's Rust audit fix round (board row 48, tally E8 T1 and T2, `a2aa434` to `594ba9e`), landed on `main` as round 10 on 2026-12-15. Three read-only reviewers covered the engine, the charges and migrations, and the replay with the UI; local CI ran twice (`all-cw10`, `all-cw10b`).
- **The fixes made locally** are below, each with its test and failing control (rule 12).
- **The findings left for the cloud** are board row 49, tally E8 T4.
- **The questions** Q249 to Q274 are in [row-48-questions.md](../2026-12-14/row-48-questions.md); Q275 is below. The next row is 276.

## Fixed locally

- **`2dae80c`: an exact multiple of the freeze quantity paid for an empty slice (SIM-29).**
  - `costs/freeze.rs` `Slicing::slices` gave 3,600 at a freeze of 1,800 the slices `[(2, 1800), (1, 0)]`, and `brokerage::sliced` charges every slice with orders above 0.
  - So a flat ₹20 plan charged ₹60 while `brokerage_orders` said 2. The remainder now counts an order only when it holds a quantity.
- **`479da62`: migration 0020's trigger now names its schema (Q253).**
  - `pg_restore` sets `search_path` to `''`, so the test stack's copy of the live admin tables failed on every charge row once 0020 applied. `test_stack_copy.sh` failed in CI's release stage.
  - The function now reads `public.charge_rates` and `public.charge_rates_basis_group`.
  - The copy turns the trigger off for its one insert, so a live tie comes across as Q253 expects, and turns it on again after.
  - 0020 is edited in place, since no kept database has applied it.
- **`7e3ad61`: the charges page keeps still.**
  - The tie and one-sided notes were drawn above the table when the rows arrived, and moved its entry form (shift 0.17 at desktop, 0.63 at 375 wide, against 0.1). They now follow the table.

## For the cloud (row 49, E8 T4)

- **N1 (rule 9's class): a stored run is read through `validate()`.**
  - This round adds three rules that can refuse an old document: a positive `mtm` stop, a pct stop or target of 0, and a value swept from 0.
  - For such a run, `metrics/stored.rs` and `jobs/charged.rs` `validated()` refuse the document. Its positions fall back to legs, and its adjustments fail with "no longer validates".
  - A new run or a replay attach of such a saved version answers 500 (`http/run_setup.rs` `document_of`, `replay/attach.rs` `resolved`).
  - **The fix:** read a stored run's document by the reader alone (no semantic rules). Refuse a new run of such a version with 422 and its issues. Update the analytics-plan and http-api lines on "no longer validates".
  - **Test:** a stored run with a positive `mtm` stop still reads and adjusts.
- **N2 (rule 6, RA-R1's class): readers of the whole book.**
  - `replay/alert_market.rs` `options_held` reads `manual.book().legs()`, so after a seek back the chain frame's Greeks are worked for strikes entered later.
  - `Manual::held_legs(second)` also reads the whole book; its callers filter by `entry_second`. Read the book as of the second in one place.
- **N3: `replay/keyed.rs` keeps a refusal under its key.**
  - A retried key after `AheadOfReplay` or `NoPrice` repeats the old refusal once the replay has reached the second.
  - A repeated key after a seek back answers its original fill, later than the replay's second.
  - Keep only answers that booked, or say why not.
- **N4: an equity leg with a plan reads "brokerage at least" forever.** 0019 lets a freeze row name only the four F&O kinds, and the cash market has no freeze quantity. This is Q275, for the operator; meanwhile it stays as built.
- **N5 (SPEC-28: within the session): crossings across a day boundary.** `expr/cross.rs`'s same-session guard applies only across an unknown sample. Add a test that carries an evaluator over a day boundary, so that a cross never fires from yesterday's last pair to today's first.
- **N6: smaller items.**
  - `metrics/fill_quality.rs` `crossed_label` says the orders "waited for a sound one", but it counts orders that never filled too.
  - `sim/book.rs` `note_crossed` counts only under `Model::Touch`. Say whether that is meant.
  - `calendar/session_dte.rs` cannot tell a year entered with no holidays from one never entered.
- **The worker's memory-limit test fails 3 times in 4 on `falcon`, on `main`'s worker too.**
  - `test_limits.py::test_a_child_past_its_memory_limit_fails_the_job_naming_it_and_the_next_runs` fails because the child dies by signal 11 under `RLIMIT_AS`, as a library fails to map, and is named "killed by signal 11".
  - D4 says an analysis stopped by its memory limit is named in a partial report, so name that end as the memory limit.
- **Flaky under the full suite:** `later_kind::one_with_only_its_view_goes_and_its_run_s_delete_takes_what_is_left` answered 409 once ("the run's analysis is running"). It passed 3 of 3 alone.

## Q275

- **Q275: an equity leg's brokerage under a freeze-slicing plan (N4).**
  - Should an equity (cash) leg count as one order, with its brokerage not marked a floor, since the cash market has no freeze quantity?
  - **Meanwhile:** marked a floor, as SIM-29's words read for any contract with no freeze quantity in force.
