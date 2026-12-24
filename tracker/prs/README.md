# Pull Request Tracking

This directory contains PR planning documents for Il Teatrino development. Each PR file groups related tasks from the tracker to meet the minimum file count requirement for reviewers (25-100 files).

## Active PRs by Category

### v1.0.0 — Validation & Browser (M-011-M-014, M-030)
| PR | Title | Files | Status | Tasks | Milestones |
|----|-------|-------|--------|-------|------------|
| [PR-008](./PR-008.md) | Validation Boundaries & Browser | 55 | Built, no pull request yet | T-033, T-035-T-037, T-049-T-050 | M-011-M-014, M-030 |

### Cuts, Takes and Jackdaw Updates (M-032-M-034)
No release version is assigned yet.

| PR | Title | Files | Status | Tasks | Milestones |
|----|-------|-------|--------|-------|------------|
| [PR-014](./PR-014.md) | Cuts and Takes | Not estimated | Not Started; waits for T-095 and T-096 | T-011, T-097-T-102 | M-032, M-003 |
| [PR-015](./PR-015.md) | Jackdaw Update | Not estimated | Not Started; port waits for a stable release | T-103-T-105 | M-033 |
| [PR-016](./PR-016.md) | Compare and Video | Not estimated | Not Started | T-106-T-109 | M-034 |

### v1.1.0 — Silent Acting (M-015, M-019-M-025)
| PR | Title | Files | Status | Tasks | Milestones |
|----|-------|-------|--------|-------|------------|
| [PR-009](./PR-009.md) | Hand Rig & Diagnostics | 30 | Not Started | T-063-T-067 | M-019 |
| [PR-010](./PR-010.md) | Grasping & Interaction | 35 | Not Started | T-068-T-071 | M-021 |
| [PR-011](./PR-011.md) | Facial & Gesture Controls | 28 | Not Started | T-060-T-062, T-072-T-073 | M-015, M-020 |
| [PR-012](./PR-012.md) | Eye Controls & Editor | 30 | Not Started | T-074-T-078 | M-019, M-023 |
| [PR-013](./PR-013.md) | MCP Operators & Demonstrations | 27 | Not Started | T-079-T-082 | M-023, M-025 |

File estimates may overlap across PRs. PR-014 to PR-016 have none yet.

**Open tasks without a plan:** T-005, T-014, T-083, T-084, the T-095 and T-096 spikes, and T-110 to T-118. T-038 waits for PR-014. Their remaining work is in [TASKS.md](../TASKS.md).

## PR Dependencies

```
T-095 + T-096 (spikes)
    └── PR-014 (Cuts and Takes)
        ├── PR-008: T-038 only
        ├── PR-009: saved poses in T-065 and T-066
        ├── PR-010: T-071 only
        ├── PR-011: T-073 only
        ├── PR-012 (Eyes and Editor): per-cut values
        └── PR-016 (Compare and Video)

PR-009 (Hand Rig)
    └── PR-010 (Grasping) depends on hand rig

PR-011 (Facial)
    └── PR-012 (Editor) benefits from facial controls

PR-014 + PR-016 + PR-009 + PR-010 + PR-011 + PR-012
    └── PR-013 (MCP & Demos)

Stable Jackdaw release
    └── PR-015: T-104 and T-105, whatever else is open. T-103 can start now
```

**Suggested order:** T-095 and T-096, PR-014, PR-009, PR-010, PR-011, PR-012, PR-016, PR-013. The independent parts of PR-009 and T-103 can run alongside.

## Merged Plans

A merged plan is deleted here. First move its open items to [TASKS.md](../TASKS.md), then add it to this table. Read an old plan with `git show ecf956d:tracker/prs/PR-006.md`, or `9f8fc23` for PR-007.

| Plan | Merged as |
|------|-----------|
| PR-001 CI/CD Pipeline & Installation Foundation | [#4](https://github.com/Israel-Laguan/il_teatrino/pull/4) |
| PR-002 User Guides, Onboarding & Release Follow-through | [#5](https://github.com/Israel-Laguan/il_teatrino/pull/5) |
| PR-003 Preview & Capture Foundation | [#9](https://github.com/Israel-Laguan/il_teatrino/pull/9) |
| PR-004 Preview, Capture & Canonical Rigs | [#10](https://github.com/Israel-Laguan/il_teatrino/pull/10) |
| PR-005 Appearance & Distribution | [#11](https://github.com/Israel-Laguan/il_teatrino/pull/11) |
| PR-006 Performance, Capture Reliability & Validation | [#12](https://github.com/Israel-Laguan/il_teatrino/pull/12) |
| PR-007 Model Tools Pipeline | [#14](https://github.com/Israel-Laguan/il_teatrino/pull/14) |

## PR Creation Guidelines

1. **File Count Target**: Each PR should collect tasks totaling between 25-100 files
2. **Logical Grouping**: Tasks in a PR should be related (e.g., all hand rig tasks together)
3. **Reviewer Focus**: Group tasks that require similar expertise for efficient review
4. **Dependencies**: Order PRs so dependencies are merged first
5. **Milestone Alignment**: Keep tasks from the same milestone together when possible
6. **Version Separation**: v1.0.0 and v1.1.0 PRs are tracked separately. PR-014 to PR-016 have no version yet

## Template for New PRs

```markdown
# PR-XXX: Title

**Status:** Not Started  
**Milestones:** M-XXX (Name)  
**Total Estimated Files:** XX  
**Priority:** High/Medium/Low  

## Overview

Brief description of what this PR accomplishes.

## Tasks Included

| Task | Feature | Files | Description |
|------|---------|-------|-------------|
| **T-XXX** | F-XXX | X | Description |

## File Breakdown

### T-XXX: Task Name (X files)
- file1.md
- file2.rs
- config.yml

## Reviewer Notes

- Focus areas
- Testing required
- Dependencies

## Acceptance Criteria

- [ ] Criterion 1
- [ ] Criterion 2

## Related

- [M-XXX Features](../FEATURES.md)
- [TASKS.md](../TASKS.md)
```
