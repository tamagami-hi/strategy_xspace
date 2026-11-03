# B4 DATA evidence index

Immutable evidence for [the DATA close](../b4-data.md), final code fingerprint `58b59d3`. This is not ENGINE/PRODUCT or Stage B gate closure.

| Record | Purpose |
| --- | --- |
| [verification.json](verification.json) | Exact 31-entry whole sweep plus eight app-only refresh entries, commands/exits/timestamps/log hashes and coverage reuse basis |
| [artifact-manifest.json](artifact-manifest.json) | SHA-256 and byte length of imported captures and generated measurement records; the manifest itself and this index are anchored by their docs commit |
| [file-inventory.json](file-inventory.json), [measured-tables.json](measured-tables.json) | Current checked paths, lengths/hashes, per-file coverage and test counts |
| [coverage-rust.json](coverage-rust.json) | Final per-file Rust measurements/totals: changed app refreshed, identical core/feed reused; original full-export hash retained |
| [coverage-python.json](coverage-python.json), [coverage-ui.json](coverage-ui.json) | The single combined Python/UI test-coverage runs, unchanged inputs reused after the app-only change |
| [assertion-proofs.json](assertion-proofs.json) | All 80 DATA tests and committed proof locations: 53 original plus 27 fix cases, none repeated |
| [proofs/original/assertion-index.json](proofs/original/assertion-index.json) | Original byte-preserved index, observations, source restoration/output hashes and guard captures |
| [history/review-original.txt](history/review-original.txt), [JSON](history/review-original.json) | Original scoped review at `0a07eee`, retained unchanged |
| [history/review-followup.txt](history/review-followup.txt), [JSON](history/review-followup.json) | Approved focused D1/D2/D3/V1 follow-up at `a092dda`, not a second review |
| [history/data-commits.patch](history/data-commits.patch) | Nine DATA implementation/fix commits and bodies, preserved as evidence rather than edited source |
| [history/provider-failure.txt](history/provider-failure.txt) | Provider quota failure/recovery capture, not a code assertion failure or a claim that quota was repaired |
| [history/preserving-rebase/record.json](history/preserving-rebase/record.json) | Preservation of DATA edits and incoming operator documents; no conflict required discarding either |
| [refresh-58b59d3/verification.json](refresh-58b59d3/verification.json) | Fresh changed-app checks and exact-fingerprint 1,073-test helper proof |
| [refresh-58b59d3/rust-coverage.json](refresh-58b59d3/rust-coverage.json), [Playwright](refresh-58b59d3/playwright.json) | Changed app coverage and the two refreshed journeys |
| [refresh-58b59d3/e2e-port-after.log](refresh-58b59d3/e2e-port-after.log) | No remaining listener by `ss`; shared Postgres retained |

`checks/` contains every original passing sweep log; `refresh-58b59d3/` contains each changed-code refresh log. `proofs/fixes/` retains all D1–D3 RED/GREEN, formatting, clippy, class-search and landing captures. `history/` retains the stopped-task/restoration notes, PRODUCT V1 proof and original failing sweep.

Historical captures are byte-preserved plain text/JSON and retain the paths recorded when they ran. Those strings are execution provenance, **not live scratch citations**: this index, the canonical verification/proof records and the artifact manifest point only to committed evidence. Raw coverage exports remain in the retained workflow records; their committed per-file summaries and export hashes are sufficient for these claims. Nothing depends on deleting or recreating a workflow folder.
