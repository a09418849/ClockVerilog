# Actual verification

**English** · [繁體中文](verification.zh-TW.md)

The Python compiler generated all 18 RTL files included in generated/.
All 18 elaborated in an independent Verilog simulator. The source digest
and generated RTL digests are recorded in results/summary.json.

| Design or suite | RTL | Zero-delay mapped cells | Cell SDF min/typ/max |
|---|---|---|---|
| FIFO normal | PASS | PASS | PASS/PASS/PASS |
| FIFO reverse | PASS | PASS | PASS/PASS/PASS |
| FIFO drifting phase | PASS | PASS | PASS/PASS/PASS |
| APB binary | PASS | PASS | PASS/PASS/PASS |
| APB one-hot | PASS | PASS | PASS/PASS/PASS |
| One-hot FSM | PASS | PASS | PASS/PASS/PASS |
| Temporal pulse | PASS | PASS | PASS/PASS/PASS |
| Pipeline 1/2 stages | PASS | PASS | PASS/PASS/PASS |
| I2C read/write/clock stretch/NACK | PASS | Not supported | Not run |

The archived cell-level regression covers six designs. The backend used
for that regression could not map the I2C tri-state pads. The nine RTL
suites include I2C. The SDF results cover pre-layout cell propagation.
The cell library and mapped netlists are external to this directory.

## Reproduce the standalone tests

Run these commands from the Python directory with Python 3.9+.
The second command uses Icarus Verilog and Yosys for simulation and
generic structural checks. Both commands passed in the packaged project.

```sh
python3 scripts/test_frontend.py
python3 scripts/verify.py
```

## FIFO contract

Synchronous reset is sampled in both independent clock domains. Keep
requests low during raw reset and keep the reset asserted until both
clocks have resumed and sampled it sufficiently. Busy flags block traffic
during initialization. No guarantee for an isolated reset that releases
before a paused destination clock has sampled it. Gray pointer bit lanes
require physical skew bounds, correct pointer generation and independent
review of the data-stability protocol. SDC templates require clock periods,
first-stage D selectors and reviewed if_cdc setup/hold endpoint constraints.

## Test evidence

The actual 62 front-end cases/groups include original CDC/array/hierarchy
negative cases, pulse/reuse checks, diagnostic naming, and the newly added
pipeline, explicit latch, gate, external interface, parameters, reset,
state privacy, register slice and SDC checks. The test runner requires no
third-party Python package. Each actual RTL output, SDC and JSON is
regenerated and compared by scripts/test_frontend.py.

The APB model checked 2195 observations per encoding (265 accepted
requests, 263 completions, 2 reset aborts); one-hot checked 1267
observations including exact state encoding. FIFO three runs checked
writes/reads 121/108, 128/121 and 143/132 respectively (reset discards
outstanding words). Pulse checked 702 samples. Pipeline checked 100
samples (one-/two-internal-stage latency), I2C checked four transfers:
one write, one read with stretching, address NACK, data NACK.

## Limitations

- Python is an independent reference implementation, not evidence
  that the Rust implementation compiles or matches generated RTL.
- No generic RAM inference or new memory/Gray-pointer syntax.
- Fixed unsigned widths, fixed parameter defaults; no parameter
  overrides, general generate loops or signed expression system.
- Not a formal equivalence checker or CDC verifier.
- I2C is a single-master one-byte 7-bit address subset, no repeated
  START, arbitration, bus recovery or electrical compliance claim.
- Clock gating and intentional latch require technology-specific
  cell mapping and generated-clock/gating checks.
