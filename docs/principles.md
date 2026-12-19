# Principles

What Köchel always or never does, whatever the feature. Decisions apply them and cite them (`P2`) instead of restating them. A change that would break a principle starts with changing the principle.

## P1 API first

Every user action goes through the HTTP API. A use case starts as an endpoint; clients and acceptance tests use only the API. So the API fulfils every use case by construction, every client can do the same things, and a use case the API cannot serve is an API gap, not a client feature.

## P2 The music directory is read-only

Köchel never writes to audio files or their tags unless a user action explicitly asks for it, and no other feature needs such a write. The user's collection stays safe and a reproducible working set.

## P3 As little personal data as possible

Beyond the audio files themselves, Köchel asks the user for as little as possible: it prefers online sources (MusicBrainz) and heuristics that work without being configured. Missing or wrong data is fixed at its source, not in Köchel: users are assumed to complete MusicBrainz (e.g. missing work links or `parts` attributes) before ingesting, heuristics may rely on that, and fallbacks are optional.

## P4 Personal data in text files, databases are projections

What the user does decide is kept in text files that can be read, diffed and put under version control. Every database is a projection of these files, the audio files and online sources: it is rebuilt, never migrated, so changing a heuristic costs a rebuild and choices stay simple and revisable.

## Scope

Out of scope: playback, performance and security, devices other than a desktop.
