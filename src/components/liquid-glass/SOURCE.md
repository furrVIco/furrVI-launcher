Copied unchanged from https://github.com/bilalgursen/liquid-glass (MIT, see LICENSE) at commit 476bd84. Do not edit these files; customise through props and className. Behaviour comes from @ui-sdk/react 0.1.0-beta.13 (Apache-2.0).

FurrVI changes (2026-12-10, launcher 1.0.61), the only edits to these files:
- `glass-select.tsx`: the trigger's value is truncated to one line (`<SelectValue />` wrapped in an `overflow-clip text-ellipsis whitespace-nowrap` span: clip, not hidden, so nothing can scroll it sideways,
  `gap-2` on the trigger), and options are `min-h-10 py-2 leading-snug` instead of `h-10`, so long labels such as
  the graphics page's frame generation choices wrap inside their row instead of overlapping the next one.
