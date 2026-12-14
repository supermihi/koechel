# User stories

What Köchel should do for the user, and whether it does. One file per story, named by ID. New stories come from actual use, not theory.

Header: exactly `title`, `tags` ([vocabulary](../../AGENTS.md#where-things-are)), `status`, `summary` (one line), `missing`, each on one line; `missing` is empty unless `partial`.

| Status | Meaning |
|---|---|
| `complete` | works through the API and has acceptance tests (named after the story) |
| `partial` | usable, but `missing` says what lacks |
| `planned` | not usable; the data model should support it, no further design |
| `idea` | not usable; must not constrain the design |

Body: the story from the user's perspective, *related data* (MBIDs) as needed, *acceptance criteria* for behaviour the story does not already imply, and optionally a walkthrough in terms of [ui.md](../reference/ui.md), only if the interaction is not obvious. Search and auto-complete details in a story are exemplary, they depend on the collection.
