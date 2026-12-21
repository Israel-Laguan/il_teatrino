# Pull Request Tracking

This directory contains PR planning documents for Il Teatrino development. Each PR file groups related tasks from the tracker to meet the minimum file count requirement for reviewers (25-100 files).

## Active PRs by Category

### v0.6.0 — Distribution & Documentation (M-031)
| PR | Title | Files | Status | Tasks | Milestones |
|----|-------|-------|--------|-------|------------|
| [PR-001](./PR-001.md) | CI/CD Pipeline & Installation Foundation | 34 | In Progress: release evidence pending | T-051-T-054 | M-031 |
| [PR-002](./PR-002.md) | User Guides, Onboarding & Release Follow-through | 45 | In Progress: platform evidence pending | T-055-T-059, T-083 | M-031 |

### v0.6.0 — Core Features (M-001-M-006)
| PR | Title | Files | Status | Tasks | Milestones |
|----|-------|-------|--------|-------|------------|
| [PR-003](./PR-003.md) | Preview & Capture Foundation | 36 | Not Started | T-001-T-005, T-011 | M-001, M-003 |
| [PR-004](./PR-004.md) | Canonical Rigs & Constraints | 34 | Not Started | T-006-T-010 | M-002 |
| [PR-005](./PR-005.md) | Appearance & Distribution | 26 | Not Started | T-018-T-022 | M-005, M-006 |
| [PR-006](./PR-006.md) | Performance & Validation | 38 | Not Started | T-015-T-017, T-027-T-032 | M-004, M-007-M-012 |

### v0.6.0 — Model Tools (M-026-M-030)
| PR | Title | Files | Status | Tasks | Milestones |
|----|-------|-------|--------|-------|------------|
| [PR-007](./PR-007.md) | Model Tools Pipeline | 48 | Not Started | T-039-T-048 | M-026-M-029 |
| [PR-008](./PR-008.md) | Validation Boundaries & Browser | 30 | Not Started | T-033-T-038, T-049-T-050 | M-011-M-014, M-030 |

### v0.7.0 — Silent Acting (M-015, M-019-M-025)
| PR | Title | Files | Status | Tasks | Milestones |
|----|-------|-------|--------|-------|------------|
| [PR-009](./PR-009.md) | Hand Rig & Diagnostics | 30 | Not Started | T-060-T-064 | M-020 |
| [PR-010](./PR-010.md) | Grasping & Interaction | 35 | Not Started | T-065-T-068 | M-021 |
| [PR-011](./PR-011.md) | Facial & Eye Controls | 28 | Not Started | T-069-T-073 | M-015, M-019 |
| [PR-012](./PR-012.md) | Editor & MCP Integration | 32 | Not Started | T-074-T-078 | M-021, M-023 |
| [PR-013](./PR-013.md) | MCP Operators & Demonstrations | 25 | Not Started | T-079-T-082 | M-023, M-025 |

## Summary Statistics

| Metric | Count |
|--------|-------|
| Total PRs | 13 |
| Total Tasks (v0.6.0) | 51 |
| Total Tasks (v0.7.0) | 24 |
| **Total Tasks Covered** | **75** |
| Total Estimated Files (v0.6.0) | 287 |
| Total Estimated Files (v0.7.0) | 150 |
| **Total Estimated Files** | **437** |
| Average Files per PR | 34 |
| Tasks with File Estimates | 75/75 (100%) |

## PR Dependencies

```
PR-009 (Hand Rig)
    └── PR-010 (Grasping) depends on hand rig

PR-011 (Facial)
    └── PR-012 (Editor) benefits from facial controls

PR-009 + PR-010 + PR-011 + PR-012
    └── PR-013 (MCP & Demos) depends on all v0.7.0 PRs
```

## Completed Tasks (Not in PRs)

The following tasks are marked as completed in the tracker and are not included in active PRs:
- T-023, T-024, T-025, T-026 (M-002: Canonical Rigs - v1 contract implementation)
- T-027, T-028, T-029, T-030 (M-007-M-010: Performance baseline, compression, LOD, animation)
- T-034 (M-014: Editor and evidence verification)

## PR Creation Guidelines

1. **File Count Target**: Each PR should collect tasks totaling between 25-100 files
2. **Logical Grouping**: Tasks in a PR should be related (e.g., all hand rig tasks together)
3. **Reviewer Focus**: Group tasks that require similar expertise for efficient review
4. **Dependencies**: Order PRs so dependencies are merged first
5. **Milestone Alignment**: Keep tasks from the same milestone together when possible
6. **Version Separation**: v0.6.0 and v0.7.0 PRs are tracked separately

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

- v0.7.0 roadmap was extracted from the original `tracker/SILENT_ACTING_0.7.0.md` (now deleted)
- Usable parts were incorporated into [docs/SILENT_ACTING.md](../../docs/SILENT_ACTING.md)
- Task breakdown and file estimates were created by analyzing the roadmap milestones
