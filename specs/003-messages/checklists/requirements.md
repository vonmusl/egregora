# Specification Quality Checklist: Messages

**Purpose**: Validate specification completeness and quality before proceeding to planning
**Feature**: [spec.md](../spec.md)

## Content Quality

- [x] No implementation details (languages, frameworks, APIs) — beyond the declared exceptions below
- [x] Focused on user value and business needs
- [x] Written for non-technical stakeholders, as far as a library allows
- [x] All mandatory sections completed

## Requirement Completeness

- [x] No [NEEDS CLARIFICATION] markers remain — FR-005 settled at clarify (the credential, once per link)
- [x] Requirements are testable and unambiguous
- [x] Success criteria are measurable
- [x] Success criteria are technology-agnostic (no implementation details) — SC-005 names the reference board, as the other domains do
- [x] All acceptance scenarios are defined
- [x] Edge cases are identified
- [x] Scope is clearly bounded
- [x] Dependencies and assumptions identified

## Feature Readiness

- [x] All functional requirements have clear acceptance criteria
- [x] User scenarios cover primary flows
- [x] Feature meets measurable outcomes defined in Success Criteria
- [x] No implementation details leak into specification

## Declared exceptions — where technology is named, and why

The constitution lets a specification name technology only where the name is the rule. This list is
meant to shrink.

- Ed25519 without prehash, and its strict check (FR-002, FR-003): the one signature egregora makes,
  which every member applies alike
- The limits (the table *Limits*): the sizes and timings every member of a group applies alike
- The body bound (FR-020): the one size the application declares, which every member of a group applies
  alike
- The reference board (SC-005): the smallest machine the success criteria are measured on

## Notes

- Items marked incomplete require spec updates before `/speckit-clarify` or `/speckit-plan`
