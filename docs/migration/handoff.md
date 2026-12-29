# Handoff for the next session

Use [handoff.json](handoff.json) relative to this directory. The branch is `migration/phase-1-preservation`. Obtain its final SHA with `git rev-parse migration/phase-1-preservation`. The source and destination fields identify comparison inputs, not the documentation commit. Retain the branch or the bundle before publishing references.

## Inventory

218 records include 26 already present (25 identical module files and the cut evaluator with only a crate rename), three diverged, 11 direct, 82 requiring adaptation, 37 requiring reimplementation and 59 reference entries. The 130 proposed transfers exclude the three files where destination changes must be retained. These are implementation-level estimates. Identical code does not establish application parity.

## Order and publication

1. Compare both current heads to [the baseline](baseline.md). Keep destination playback.rs, NamedPose keys, speed, start and validation. Read #5 and review open overlaps in #3, #4, #7 and #9.
2. Review the independent palm and acting patches. Build import, motion and optimization adapters before browser integration. Restore generator and body compatibility before runtime contact.
3. Integrate scores, hand contact and staged cuts. Check captures and editor action mapping. Use the final verification unit to replay demos. Follow each unit’s depends_on array before scheduling it.
4. The 14 issue files are local drafts. Before publishing, resolve links to an accessible immutable preservation commit. Use the destination’s existing issue when scope overlaps and record the resulting issue mapping. Obtain separate permission to publish.

## Evidence to retain

Keep the original normalization and retargeting code, skin and palm contact, carry and gaze timing, body replacement safety, corrected head geometry, seam tests, stable draw order, asynchronous export timeout and recovery. Retain the legacy scores, generators, model credits, driver-specific sheet metadata and test assets. [Verification](regression-matrix.md) distinguishes direct patch checks from source snapshots.

Human review remains necessary for model redistribution, changes to blend and serialization contracts, acceptable visual differences across drivers and eventual retirement. The GPU test passed on retry after a readiness timeout. Monitor cold captures and complete live playback before claiming parity.

## External verification follow-up

All 27 original Python tests passed across runs, including the five previously blocked or skipped cases. Both Matrix checks passed. See [asset evidence and reproduction](external-verification.md).

## Local review after PR #40

The remote PR snapshot was 47fe19a. Local commit 721717e strengthens the destination palm regression. Use the latest local preservation branch or its bundle for the updated patch and checksum. Published snapshot links will miss the follow-up. No receiving issue has been filed.

Both main revisions matched the baseline on re-fetch. The [transfer check](verify_transfers.py) verifies the historical comparison and the packages in a temporary clone. The [review results](regression-matrix.md#local-review-of-the-transfer-packages) supplement the original results.json. Keep [the retirement gates](retirement-checklist.md) open pending integration, live comparison and the separate Ragatta audit.
