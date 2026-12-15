# Range-boundary fixture

This is an original controlled fixture for Kriya's offline execution-kernel
slice. It is not copied from Crush, Ganesh, Terminal-Bench, or another
benchmark repository.

The candidate script is `candidate/range_window.sh`. It should print every
nonnegative integer in an inclusive start/end range, one per line. A reversed
range is a valid empty range and must produce no values. Invalid arguments are
required to print a usage error to stderr and exit with status 2. In this
offline slice, however, the simulated oracle control encodes and checks only
`exit=2`; it does not prove the stderr usage text. The stderr assertion remains
a requirement for the future real isolated fixture and oracle.

The trusted oracle material is under `oracle/`, outside the candidate file
tree. The expected observation files use this strict text format:

```text
RESULT|case_name|pass_or_fail|observed_payload
```

Payloads are comma-separated output lines for range cases. The invalid-input
control uses `exit=2`. The reference observation is evaluated with simulated
checker exit 0. The original and decoy negative controls are evaluated with
simulated checker exit 1. The malformed and missing observation files are
evaluated with exit 0 so grammar and coverage failures are isolated from the
runner exit. The oracle tests use these observation files. The offline demo
also supplies the reference observation as the fake executor's check result.
Neither the tests nor the demo execute the shell scripts.

## Candidates

- `candidate/range_window.sh` is intentionally defective: it omits the
  inclusive upper boundary.
- `candidates/reference/range_window.sh` is the known-correct reference.
- `candidates/decoy/range_window.sh` is plausible but incorrect: it omits the
  lower boundary while including the upper boundary.

The fixture is intentionally small. Real isolated candidate execution and
frozen-candidate grading remain later milestone work.
