---
title: Help me fix MusicBrainz
tags: "#projection #ui"
status: idea
summary: Köchel points out MB data that is probably wrong, and helps me fix it in MB step by step.
missing:
---

My collection looks wrong because MB is wrong, for example after another editor merged two different MB recordings ([case study](../case-study-bad-merge.md)). Köchel shows me what is suspicious and why, and gives me a plan to fix it in MB: per step a link to the right MB page, prefilled where MB allows, what to change there, and an edit note with the evidence. Later, a plugin or an AI may find such errors too and hand them to the same plan.

**Related:** [D39](../decisions/open/D39-track-identity.md) (same audio, different MB recordings), [INGEST-DIFF](INGEST-DIFF.md) (flagging *MB wrong* in a what-if diff).

**Related data:** MB recording `2ef42957-22b9-4acc-a61b-3c372606446d` on disc 12, tracks 13 and 20 of `b3203db0-659b-47ca-a463-d4101029f1eb`.

## Acceptance criteria

- One MB recording on two tracks of one release is flagged.
- The test runs on a test instance that keeps the broken state of the case study, independent of later MB fixes.

## Open

- Further signals: an MB recording performing several sibling works; one performer credited with conflicting dates; ISRC series and AcoustID as evidence.
- Which MB edit forms accept URL seeding (aliases do, `edit-alias.*`); probably not an existing release's tracklist, nor removing relationships.
