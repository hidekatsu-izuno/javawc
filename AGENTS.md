# Local development

On Linux and WSL, run builds, tests and application comparisons through
`tools/low-load` from this checkout. It serializes heavy commands across
sessions and limits their CPU affinity. Leave Cargo's job count to the
wrapper. Batch changes before rebuilding, reuse the CLI and run focused
comparisons sequentially. Source inspection and editing may proceed in parallel.

```sh
tools/low-load cargo build --offline --locked --bin javawc-cli
tools/low-load bash tests/compare-agent-classes.sh
```
