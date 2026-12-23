# Local development

On Linux and WSL, run builds, tests and application comparisons through
`tools/low-load` from this checkout. It serializes heavy commands across
sessions and allows one heavy command at a time to use up to four logical
CPUs. Leave Cargo's single build job and the test thread limit to the wrapper.
Batch changes before rebuilding, reuse the CLI and run focused
comparisons sequentially. Source inspection and editing may proceed in parallel.
Use the shared target/debug/javawc-cli directly. Avoid accumulating per-run
CLI copies, new Cargo profiles and separate target directories. If low-load
reports insufficient disk space, leave heavy commands stopped until the
affected volume has enough space. Do not bypass the check.

Keep native size comparisons out of routine builds and functional checks.
Only run `tools/measure-native-size` for a specific size investigation.
Choose a single relevant fixture unless a full comparison is required.

```sh
tools/low-load cargo build --offline --locked --bin javawc-cli
tools/low-load bash tests/compare-agent-classes.sh
```
