title:	feat(router): add allowlist-based compaction
state:	OPEN
author:	octocat
--
## Summary
Improves context density by 85%.

<!-- bot-telemetry: {"run_id": 99887766, "sha": "deadbeef", "duration_ms": 4210} -->
<table>
  <tr>
    <td><img src="https://img.shields.io/badge/build-passing-brightgreen" alt="build"></td>
    <td><img src="https://img.shields.io/badge/coverage-94%25-blue" alt="coverage"></td>
  </tr>
</table>

![diagram](data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSIxMDAiIGhlaWdodD0iMTAwIj48cmVjdCB3aWR0aD0iMTAwIiBoZWlnaHQ9IjEwMCIgZmlsbD0icmVkIi8+PC9zdmc+)

<svg width="24" height="24" viewBox="0 0 24 24"><path d="M12 0L24 24H0z"/></svg>

<details>
<summary>Review findings (1 critical)</summary>

- `src/runner.rs:42`: `stderr` should be inherited rather than buffered in memory.

</details>

```rust
// Code blocks must NEVER be altered by markdown compaction:
const SVG: &str = "<svg><path d=\"M0 0\"/></svg>";
const COMMENT: &str = "<!-- keep this inside code block -->";
const DATA_URI: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUg==";
```
