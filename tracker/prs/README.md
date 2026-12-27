# Pull Request Tracking

This directory contains PR planning documents for Il Teatrino development. Each PR file groups related tasks from the tracker to meet the minimum file count requirement for reviewers (25-100 files).

## Active PRs

No release version is assigned yet.

| PR | Title | Files | Status | Tasks | Milestones |
|----|-------|-------|--------|-------|------------|
| [PR-015](./PR-015.md) | Jackdaw Update | Not estimated | T-103 is done. The port waits for a stable release | T-103-T-105 | M-033 |

**Open tasks without a plan:** T-005, T-014, T-062, T-083, T-084, T-110 to T-114, T-116 to T-118, T-120, T-121, T-124 and T-127 to T-129. Their remaining work is in [TASKS.md](../TASKS.md).

**Suggested order:** T-104 and T-105 come first as soon as there is a stable Jackdaw after 0.20.2, whatever else is open.

## Merged Plans

A merged plan is deleted here, unless a part of it is still open. PR-015 stays for that reason: only its first part is merged, as [#24](https://github.com/Israel-Laguan/il_teatrino/pull/24). First move its open items to [TASKS.md](../TASKS.md), then add it to this table. Read an old plan with `git show ecf956d:tracker/prs/PR-006.md`, `9f8fc23` for PR-007, `f28c80e` for PR-008, `0f44599` for PR-009, `7cbadca` for PR-010, `972a71c` for PR-011 or `497de23` for PR-012. PR-013, PR-014 and PR-016 are in `92bb023`, as in `git show 92bb023:tracker/prs/PR-016.md`.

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
| PR-013 MCP Operators & Demonstrations | [#20](https://github.com/Israel-Laguan/il_teatrino/pull/20) |
| PR-014 Cuts and Takes | [#21](https://github.com/Israel-Laguan/il_teatrino/pull/21), [#22](https://github.com/Israel-Laguan/il_teatrino/pull/22), [#23](https://github.com/Israel-Laguan/il_teatrino/pull/23) |
| PR-016 Compare and Video | [#26](https://github.com/Israel-Laguan/il_teatrino/pull/26), [#27](https://github.com/Israel-Laguan/il_teatrino/pull/27), [#28](https://github.com/Israel-Laguan/il_teatrino/pull/28), [#29](https://github.com/Israel-Laguan/il_teatrino/pull/29) |

## PR Creation Guidelines

1. **File Count Target**: Each PR should collect tasks totaling between 25-100 files
2. **Logical Grouping**: Tasks in a PR should be related (e.g., all hand rig tasks together)
3. **Reviewer Focus**: Group tasks that require similar expertise for efficient review
4. **Dependencies**: Order PRs so dependencies are merged first
5. **Milestone Alignment**: Keep tasks from the same milestone together when possible
6. **Version Separation**: v1.0.0 and v1.1.0 PRs are tracked separately. PR-014 and later have no version yet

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
