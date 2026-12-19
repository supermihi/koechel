# Decisions

Why Köchel is as it is, what was rejected, and what is undecided. One file per decision, `D<n>-<slug>.md`: decided ones here, undecided ones in [open/](open/). Deciding one rewrites it and moves it up. IDs are shared by both.

- Header: exactly `title`, `tags` ([vocabulary](../../AGENTS.md#where-things-are)), `summary` (one line: the decision, or the question).
- Body: context, choice, rejected alternatives, why; for open ones the options or questions. Key decisions only, about 10 lines. How it works in detail goes to the [reference](../reference/).
- A decision cites the [principles](../principles.md) it applies (`P4`) and does not restate them.
- One decision per question, not per increment: extend or rewrite the existing one where there is one.
- A rejected alternative is kept only if someone would plausibly propose it again and the reason against it isn't obvious.
- A changed decision is rewritten; git has the history. A replaced one is folded into its successor and deleted. IDs are never reused, so gaps are deleted entries.
