# Case study: a wrong recording merge

Investigated on 2026-12-20 against the local MB mirror (replication sequence 191346), AcoustID, and the owner's files of _Klavier Kaiser: 14 große Pianisten_ (MB release `b3203db0-659b-47ca-a463-d4101029f1eb`), after re-fetching `reference` made `alb_artist_by_keyboard` fail: the album has 88 recordings instead of 87. This case motivated [MB-FIX](stories/MB-FIX.md).

## What happened

On 2026-09-25 two MB recordings were merged into `2ef42957-22b9-4acc-a61b-3c372606446d` (Barenboim, Mendelssohn, _Lied ohne Worte_ op. 62 no. 6 "Frühlingslied", 1973-06): `6bae442a-c392-4e5d-b738-5aebbbaa793b` and `b8dfd833-e73b-4f54-b04b-8fda9bcbc8dd`. The first is op. 38 no. 6 "Duetto" (1974), a different piece. The edit notes say "Same ISRC, same performer" and "Same AcoustID, same performer".

Since then:

- Disc 12 tracks 13 (Duetto) and 20 (Frühlingslied) of the box, and tracks 13 and 20 of its sub-release `cd1443bf-76fb-4881-a8c3-f4e7a70249b1`, share one MB recording.
- The MB recording performs three works: op. 62 no. 6 (1973-06), op. 38 no. 6 (1974), op. 62 no. 4 (undated; its origin is unknown, maybe the merges of 2026-09-22, `c3167f30…`, `0243d566…`). It credits Barenboim on piano twice, 1973-06 and 1974.
- With several works, both tracks become recordings without a work (D12), hence 88.

## The evidence against the merge

- **ISRC.** The DG session numbers the pieces in order: op. 38 nos. 1–6 are `DEF0573020{81…86}`, op. 62 nos. 1–6 `DEF0573021{01…06}`. The merged MB recording has only `DEF057302106` (Frühlingslied). The Duetto's is `DEF057302086`, on the DG original `4fe670d9-92a9-4b37-9b62-9ebb301f92a9`.
- **AcoustID.** Raw fingerprints from acoustid.org compared with the owner's files (`fpcalc -raw`, bit error rate at the best offset; ≈0 is the same audio, ≈0.45 unrelated):

  | AcoustID | Linked to MB recordings | vs. Duetto file | vs. Frühlingslied file |
  |---|---|---|---|
  | `8545e785-5eef-473c-931b-6fe804a3f95b` (9 fingerprints) | `2ef42957`, `4fe670d9`, `7b732cb8` (op. 38 no. 5) | 0.001–0.12 | 0.45 |
  | `bdb94451-9460-43d6-a373-21f4f0428d3d` (3 of 11 readable) | `2ef42957`, `1cab57cc` | 0.45 | 0.08–0.14 |

  `8545e785` is the Duetto; its links to the Frühlingslied and to op. 38 no. 5 are wrong.
- **Visible in MB itself:** two tracks of one release, lengths 133 s and 126 s, recording dates 1974 and 1973-06, three sibling works.

## The fix in MB

A merge cannot be undone, but the right target exists:

1. In the release editor of `b3203db0` (disc 12, track 13) and `cd1443bf` (track 13), set the MB recording to `4fe670d9`.
2. On `2ef42957`, remove the performance of op. 38 no. 6, the performance of op. 62 no. 4, and the 1974 piano credit.
3. On acoustid.org, unlink `8545e785` from `2ef42957` and `7b732cb8`.
4. Leave an edit note for the merging editor with the evidence above.

After replication, `cargo testdata fetch` and the test passes again.

## Test data

The broken state is in the mirror only until the fix replicates. A test instance that keeps it (`testdata/bad-merge`, whose extract holds only disc 12 of `b3203db0`) must be fetched before step 1 and not again.
