# Migration baseline

Both GitHub main branches were fetched on 2026-12-29. The clean source main at Documents/Codex/2026-12-29/he/il_teatrino matched [Il Teatrino 1.1.1](https://github.com/Israel-Laguan/il_teatrino/commit/6309cab4e6bf47d47ec596f73392b9c1f7658693) (`6309cab4e6bf47d47ec596f73392b9c1f7658693`). The working branch is `migration/phase-1-preservation` in an isolated worktree. The primary scene-cli main matched [the destination](https://github.com/Israel-Laguan/scene-cli/commit/1668a5e1d1a165e1baa7cbc9a555ffe9bfcd602b) (`1668a5e1d1a165e1baa7cbc9a555ffe9bfcd602b`). Its untracked docs/character-import-plan.md is excluded and untouched. All patch work used disposable clones.

The destination NOTICE credits Ragatta f666b62 and Il Teatrino 7444d8590d5e84bf685cde83717161bef22c03e3. Destination 444df03 imported the code. Later commits added CI and lint fixes. Source 2a45a8e and bb93d54 changed generated anatomy, replacement safety and capture. Source issue #37 still calls for comparative benchmarks. Do not infer present speed from the commit title.

## Workspace

Rust 2024, minimum 1.95, stable with rustfmt and Clippy. The root defaults to the extension alone. Its workspace also contains core and il_teatrino_model. tools/Cargo.toml and tools/Cargo.lock govern offline commands and browser/wasm. Native editing requires the matching Jackdaw 0.20.2 SDK and Bevy 0.20. Use the repository scripts for target packaging and signing. Keep keys outside source control. See [building](../BUILDING.md), [verification](regression-matrix.md) and [asset locations](asset-manifest.json).

## Local remote-tracking tips outside main ancestry

These may be squash-merged. Review remaining unique changes before retirement. The mannequin-quality tip has no crates/ delta from the pinned main. No side branch was integrated.

```
origin/claude/busy-einstein-yod5ea bfc15cd fix: keep a lifted prop up for a hand that held it first, and accept T-122
origin/claude/great-ramanujan-2phgct c7a1acb Check the copied camera before adopting an imported cut
origin/claude/inspiring-feynman-k75aau 45f38b0 Record the decisions of PR-016, and say exactly what is open and was checked
origin/claude/intelligent-tesla-i6wcxm 1308b1e Fix the second review of the new buttons
origin/claude/jolly-pasteur-cbj5vn 20a7257 Give up after 30 seconds if an export waits for a picture or a file
origin/claude/mannequin-quality b1bb118 Correct the distance of the measured palm
origin/claude/nifty-galileo-emwy2s 8523fbe Draw captures in scene order, so cold sessions are equal (T-005)
origin/claude/quirky-albattani-sqtqv7 33769bf fix: address the third review of PR-012
origin/claude/sleepy-albattani-sw1258 b37106b List the actors of a record by their ids
origin/claude/vigilant-feynman-7opi87 5314151 Protect photos with the name of an image of depth, and read links with numbers
origin/claude/zen-heisenberg-pzpfa1 d1a19cd style: format the gesture test
origin/docs/speed-on-a-graphics-card 3387bf0 Let the capture tests compare the scene as the editor does
origin/pr-003-preview-capture 3309825 fix: address core and capture review findings
origin/pr-004-preview-capture-rigs 3cc73a0 Refactor capture readiness and asset processing
origin/pr-006-performance-capture-validation f0d25ea fix: keep billboard actors editable and tighten capture checks
```
