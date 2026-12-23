# Pull Request Tracking

This directory contains PR planning documents for Il Teatrino development. Each PR file groups related tasks from the tracker to meet the minimum file count requirement for reviewers (25-100 files).

## Active PRs by Category

### v1.0.0 — Distribution & Documentation (M-031)
| PR | Title | Files | Status | Tasks | Milestones |
|----|-------|-------|--------|-------|------------|
| [PR-001](./PR-001.md) | CI/CD Pipeline & Installation Foundation | 33 | Merged; installation evidence moved to PR-004 | T-051-T-054 | M-031 |
| [PR-002](./PR-002.md) | User Guides, Onboarding & Release Follow-through | 45 | Merged; T-058 and T-083 moved to PR-004 | T-055-T-059, T-083 | M-031 |

### v1.0.0 — Core Features (M-001-M-006)
| PR | Title | Files | Status | Tasks | Milestones |
|----|-------|-------|--------|-------|------------|
| [PR-003](./PR-003.md) | Preview & Capture Foundation | 48 | Merged as [#9](https://github.com/Israel-Laguan/il_teatrino/pull/9); remaining work moved to PR-004 | T-001-T-005, T-011-T-014 | M-001, M-003 |
| [PR-004](./PR-004.md) | Preview, Capture & Canonical Rigs | 34 original; follow-up unestimated | Not Started | T-001-T-005, T-006-T-014, T-058, T-083 | M-001, M-002, M-003, M-031 |
| [PR-005](./PR-005.md) | Appearance & Distribution | 26 | Not Started | T-018-T-022 | M-005, M-006 |
| [PR-006](./PR-006.md) | Performance, Capture Reliability & Validation | 38 original; follow-up unestimated | Implemented on its branch; manual visual review and cold determinism open | T-004-T-005, T-014-T-019, T-022, T-027-T-032, T-058, T-083-T-084 | M-001-M-012, M-031 |

### v1.0.0 — Model Tools (M-026-M-030)
| PR | Title | Files | Status | Tasks | Milestones |
|----|-------|-------|--------|-------|------------|
| [PR-007](./PR-007.md) | Model Tools Pipeline | 48 | Not Started | T-039-T-048 | M-026-M-029 |
| [PR-008](./PR-008.md) | Validation Boundaries & Browser | 30 | Not Started; T-034 complete | T-033-T-038, T-049-T-050 | M-011-M-014, M-030 |

### v1.1.0 — Silent Acting (M-015, M-019-M-025)
| PR | Title | Files | Status | Tasks | Milestones |
|----|-------|-------|--------|-------|------------|
| [PR-009](./PR-009.md) | Hand Rig & Diagnostics | 30 | Not Started | T-063-T-067 | M-019 |
| [PR-010](./PR-010.md) | Grasping & Interaction | 35 | Not Started | T-068-T-071 | M-021 |
| [PR-011](./PR-011.md) | Facial & Gesture Controls | 28 | Not Started | T-060-T-062, T-072-T-073 | M-015, M-020 |
| [PR-012](./PR-012.md) | Eye Controls, Editor & MCP Integration | 32 | Not Started | T-074-T-078 | M-019, M-023 |
| [PR-013](./PR-013.md) | MCP Operators & Demonstrations | 25 | Not Started | T-079-T-082 | M-023, M-025 |

## Summary Statistics

File estimates are historical and may overlap across PRs. PR-004's carried-forward work has not been re-estimated.

| Metric | Count |
|--------|-------|
| Total PRs | 13 |
| Tasks Covered (v1.0.0, including completed) | 56 |
| Tasks Covered (v1.1.0) | 23 |
| **Total Tasks Covered** | **79** |
| Total Estimated Files (v1.0.0) | 302 |
| Total Estimated Files (v1.1.0) | 150 |
| **Total Estimated Files** | **452** |
| Average Files per PR | 35 |
| Tasks with File Estimates | 79/79 (100%) |

## PR Dependencies

```
PR-009 (Hand Rig)
    └── PR-010 (Grasping) depends on hand rig

PR-011 (Facial)
    └── PR-012 (Editor) benefits from facial controls

PR-009 + PR-010 + PR-011 + PR-012
    └── PR-013 (MCP & Demos) depends on all v1.1.0 PRs
```

## Completed Tasks Retained in Plans

These tasks remain in PR-006 and PR-008 as completed context. Their task rows and acceptance criteria are marked complete; they are not outstanding work:
- [T-027–T-030](./PR-006.md) (M-007–M-010: Performance baseline, compression, LOD, animation)
- [T-034](./PR-008.md) (M-014: Editor and evidence verification)

Completed T-023–T-026 remain in [TASKS.md](../TASKS.md) as historical work and are not assigned to an active PR.

## PR Creation Guidelines

1. **File Count Target**: Each PR should collect tasks totaling between 25-100 files
2. **Logical Grouping**: Tasks in a PR should be related (e.g., all hand rig tasks together)
3. **Reviewer Focus**: Group tasks that require similar expertise for efficient review
4. **Dependencies**: Order PRs so dependencies are merged first
5. **Milestone Alignment**: Keep tasks from the same milestone together when possible
6. **Version Separation**: v1.0.0 and v1.1.0 PRs are tracked separately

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

## Archive

Completed PRs should be moved to an archive subdirectory or have their status updated to "Completed" with merge date.

## Source Documents

- v1.1.0 roadmap was extracted from the original `tracker/SILENT_ACTING_0.7.0.md` (now deleted)
- Usable parts were incorporated into [docs/SILENT_ACTING.md](../../docs/SILENT_ACTING.md)
- Task breakdown and file estimates were created by analyzing the roadmap milestones
