# Features

What Il Teatrino is for, what it leaves to others, and what is still planned. The project is mostly complete and in [maintenance](../CONTRIBUTING.md#project-status): only Jackdaw updates are planned, and other features are open to contributors. What it can do today is in the [guides](../README.md#documentation). The goals and acceptance criteria of finished features are in git: `git show 19db29e:tracker/FEATURES.md`.

## Who owns what

- **Jackdaw:** scene hierarchy, selection, transform and light inspectors, `GltfSource`, `.bsn` files, `component.set`, undo and redo, `jd mcp`, dock windows.
- **Il Teatrino:** components for cuts, poses, actors and tracks, the operators for them, preview isolation, readiness checks, offscreen capture, cel compositing and provenance, and its windows.
- **[core](../crates/core/):** `state_at`, `RigProfile` and canonical poses, `LookAt`, `AimAt`, sockets and IK. It came from Ragatta and stays free of Bevy.

Two rules hold for every feature: old scenes open and look the same, and old scores play the same.

## Planned

<a id="f-042"></a>
### F-042: Jackdaw updates

- **Goal:** move to each new stable Jackdaw without losing scenes, and see breakage early.
- **Done when:** scenes from the previous version open with equal values, and their captures match or each difference is explained. The plan is [PR-015](prs/PR-015.md).

## Not reached

- **The browser page** for the model tools (F-026) works, but is not hosted anywhere.

## Left out on purpose

For silent acting 1.1.0: audio playback, analysis and speech recognition, text-to-speech, forced alignment, cloud services, new characters, and changes to Ragatta. For cuts and takes, see [the decisions](CUT_AND_TAKE_FINDINGS.md#not-doing).
