---
title: See where my ingestion stands
tags: "#files #ui #web"
status: partial
summary: A page next to search shows how much is left to identify and add, where it is, and what to do next.
missing: going to the next identified release; the identified and added releases are not limited to the chosen directory; no acceptance test of the web app itself
---

I open the files page beside the search page. It shows how many files are candidates, by how strongly they point to a release, identified but not added, added and parked, by their number, total length or size, as I choose. A tree of my directories shows for each how much below it is not matched yet. From a strength, a directory or the matched releases I go straight to the next one to work on ([INGEST-QUEUE](INGEST-QUEUE.md), [INGEST-FILE](INGEST-FILE.md), [INGEST-DIFF](INGEST-DIFF.md)). I start a scan from here, and the page marks which step to take next. The music directories are set up once, in the settings, not on this page.

Decisions: [D38](../decisions/D38-ingestion-of-real-collections.md). Page: [Files page](../reference/ui.md)

## Acceptance criteria

- The numbers of a directory add up to those of its subdirectories and files.
- Parked files are counted apart and not as left to do.
