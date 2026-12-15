# Local development

On Linux and WSL, run builds, tests and application comparisons through
`tools/low-load` from this checkout. It serializes heavy commands across
sessions and limits their CPU affinity. Leave Cargo's job count to the
wrapper. Batch changes before rebuilding, reuse the CLI and run focused
comparisons sequentially. Source inspection and editing may proceed in parallel.
Use the shared target/debug/javawc-cli directly. Avoid accumulating per-run
CLI copies, new Cargo profiles and separate target directories. If low-load
reports insufficient disk space, leave heavy commands stopped until the
affected volume has enough space. Do not bypass the check.

```sh
tools/low-load cargo build --offline --locked --bin javawc-cli
tools/low-load bash tests/compare-agent-classes.sh
```
