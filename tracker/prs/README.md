# Pull Request Tracking

This directory contains PR planning documents for Il Teatrino development. Each PR file groups related tasks from the tracker to meet the minimum file count requirement for reviewers (25-100 files).

## Active PRs by Category

### Cuts, Takes and Jackdaw Updates (M-032-M-034)
No release version is assigned yet.

| PR | Title | Files | Status | Tasks | Milestones |
|----|-------|-------|--------|-------|------------|
| [PR-014](./PR-014.md) | Cuts and Takes | Not estimated | Merged as [#21](https://github.com/Israel-Laguan/il_teatrino/pull/21), [#22](https://github.com/Israel-Laguan/il_teatrino/pull/22) and [#23](https://github.com/Israel-Laguan/il_teatrino/pull/23). Open: one acceptance criterion | T-011, T-038, T-097-T-102, T-122 | M-032, M-003 |
| [PR-015](./PR-015.md) | Jackdaw Update | Not estimated | T-103 is done. The port waits for a stable release | T-103-T-105 | M-033 |
| [PR-016](./PR-016.md) | Compare and Video | Not estimated | T-108 is done | T-106-T-109 | M-034 |

### v1.1.0 — Silent Acting (M-015, M-019-M-025)
| PR | Title | Files | Status | Tasks | Milestones |
|----|-------|-------|--------|-------|------------|
| [PR-013](./PR-013.md) | MCP Operators & Demonstrations | 59 in the first part | First part merged as [#20](https://github.com/Israel-Laguan/il_teatrino/pull/20). Settings per cut came with PR-014. Scenes, sheets and videos are accepted. Open: T-005 | T-079-T-082 | M-023, M-025 |

File estimates may overlap across PRs. PR-014 to PR-016 have none yet.

**Open tasks without a plan:** T-005, T-014, T-062, T-083, T-084, T-110 to T-121, and T-123 to T-125. Their remaining work is in [TASKS.md](../TASKS.md). T-119, T-123 and T-125 only wait for a review by a person.

## PR Dependencies

```
T-095 + T-096 (spikes, both passed)
    └── PR-014 (Cuts and Takes)
        └── PR-016 (Compare and Video)

PR-016
    └── Rest of PR-013: videos. Everything else does not wait

Stable Jackdaw release
    └── PR-015: T-104 and T-105, whatever else is open
```

**Suggested order:** PR-016, the rest of PR-013. T-104 and T-105 come first as soon as there is a stable Jackdaw after 0.20.2.

## Merged Plans

A merged plan is deleted here, unless a part of it is still open, as in PR-013. First move its open items to [TASKS.md](../TASKS.md), then add it to this table. Read an old plan with `git show ecf956d:tracker/prs/PR-006.md`, `9f8fc23` for PR-007, `f28c80e` for PR-008, `0f44599` for PR-009, `7cbadca` for PR-010, `972a71c` for PR-011 or `497de23` for PR-012.

| Plan | Merged as |
|------|-----------|
| PR-001 CI/CD Pipeline & Installation Foundation | [#4](https://github.com/Israel-Laguan/il_teatrino/pull/4) |
| PR-002 User Guides, Onboarding & Release Follow-through | [#5](https://github.com/Israel-Laguan/il_teatrino/pull/5) |
| PR-003 Preview & Capture Foundation | [#9](https://github.com/Israel-Laguan/il_teatrino/pull/9) |
| PR-004 Preview, Capture & Canonical Rigs | [#10](https://github.com/Israel-Laguan/il_teatrino/pull/10) |
| PR-005 Appearance & Distribution | [#11](https://github.com/Israel-Laguan/il_teatrino/pull/11) |
| PR-006 Performance, Capture Reliability & Validation | [#12](https://github.com/Israel-Laguan/il_teatrino/pull/12) |
| PR-007 Model Tools Pipeline | [#14](https://github.com/Israel-Laguan/il_teatrino/pull/14) |
| PR-008 Validation Boundaries & Browser Application | [#15](https://github.com/Israel-Laguan/il_teatrino/pull/15) |
| PR-009 Hand Rig & Diagnostics | [#16](https://github.com/Israel-Laguan/il_teatrino/pull/16) |
| PR-010 Grasping & Interaction | [#17](https://github.com/Israel-Laguan/il_teatrino/pull/17) |
| PR-011 Facial & Gesture Controls | [#18](https://github.com/Israel-Laguan/il_teatrino/pull/18) |
| PR-012 Eye Controls & Editor | [#19](https://github.com/Israel-Laguan/il_teatrino/pull/19) |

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
