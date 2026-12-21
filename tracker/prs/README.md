# Pull Request Tracking

This directory contains PR planning documents for Il Teatrino development. Each PR file groups related tasks from the tracker to meet the minimum file count requirement for reviewers (25-100 files).

## Active PRs for M-031

| PR | Title | Files | Status | Tasks |
|----|-------|-------|--------|-------|
| [PR-001](./PR-001.md) | CI/CD Pipeline & Installation Foundation | 34 | Not Started | T-051, T-052, T-053, T-054 |
| [PR-002](./PR-002.md) | User Guides & Onboarding | 36 | Not Started | T-055, T-056, T-057, T-058, T-059 |

## PR Creation Guidelines

1. **File Count Target**: Each PR should collect tasks totaling between 25-100 files
2. **Logical Grouping**: Tasks in a PR should be related (e.g., all CI/CD tasks together)
3. **Reviewer Focus**: Group tasks that require similar expertise for efficient review
4. **Dependencies**: Order PRs so dependencies are merged first

## M-031 Distribution

- **Total Files**: 70 (34 + 36)
- **Milestone**: M-031 — Distribution & Documentation Improvements
- **All Tasks Covered**: T-051 through T-059

## Template for New PRs

```markdown
# PR-XXX: Title

**Status:** Not Started  
**Milestone:** M-XXX — Name  
**Total Estimated Files:** XX  
**Priority:** High/Medium/Low  

## Overview

Brief description of what this PR accomplishes.

## Tasks Included

| Task | Feature | Files | Description |
|------|---------|-------|-------------|
| T-XXX | F-XXX | X | Description |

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

- [FEATURES.md](../FEATURES.md)
- [TASKS.md](../TASKS.md)
```

## Archive

Completed PRs should be moved to an archive subdirectory or have their status updated to "Completed" with merge date.
