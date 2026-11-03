# Experimental block fixtures

`blocks.json` fixes hand-specified cells and physical orders before the Rust
implementation. It covers both capacities, both orientations, signed price
extremes, unsigned quantity extremes, known zero quantities and unknown cells.
Its 44-byte envelopes use native C reference encoders through `generate.py`,
not the store's encoder; the JSON records the reference library versions.

The Rust tests read these frozen goldens, compare literal mask/value expectations,
and check Rust output with a separate specification-driven LZ4 decoder and zstd's
stream reader. They never regenerate a fixture during a test. Running
`python3 tests/fixtures/store/generate.py` requires the system reference LZ4/zstd
libraries and replaces only this experimental JSON, never archive fixtures.

These bytes are not a published replay store or a measured production choice.
