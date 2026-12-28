# Open work

This list says which work is open, planned or parked. The plans that it links to have the details. A task leaves it when it is done or closed.

**Finished tasks are in git**, with their results and the board that they were on: `git show 19db29e:tracker/TASKS.md` and `git show 19db29e:tracker/BOARD.md`. Those closed on 2026-12-27 and 28 are in `git show 3fd6fe3:tracker/TASKS.md`.

## Waiting for a Jackdaw release

[PR-015](prs/PR-015.md) starts with the first stable Jackdaw after 0.20.2. On 2026-12-28 there was none.

- [ ] **T-104** Port to the new Jackdaw, Bevy and Rust versions, and update the pins and compatibility docs
- [ ] **T-105** Check that old scenes open, save and capture the same after the port

## Planned

[PR-017](prs/PR-017.md) is the plan for the generated mannequin: eyes, mouth, hair, face fit and joints (T-110 to T-114).

## Parked

Nobody works on these. Each waits for one thing.

| Task | What it is | What it waits for |
| --- | --- | --- |
| **T-005** | The same cold capture in every editor session. One or two pixels can differ | A decision of the maintainer. [The cause is known](../docs/VERIFICATION.md#determinism): two surfaces cut through each other in the middle of a pixel. A fix for the ID picture would change pixels of other pictures, and there is none for the colour picture |
| **T-014** | A person reviews the Matrix and CelOutline sheets | The review of the maintainer. The sheets were made again on 2026-12-28. [Numbers, and how to make them](../docs/VERIFICATION.md#matrix-and-celoutline) |
| **T-124** | Test the face names on a model that was made with only FACS or SRanipal shapes | Such a model with a licence that allows it. None was found on 2026-12-24 and 27. On 2026-12-28 a synthetic head with 16 FACS shapes was found in [face-shape](https://github.com/sunsided/face-shape), under EUPL-1.2. It is not tested yet |
