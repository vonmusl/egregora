# Specification Quality Checklist: Delivery

**Purpose**: Validate specification completeness and quality before proceeding to planning
**Feature**: [spec.md](../spec.md)

## Content Quality

- [x] No implementation details (languages, frameworks, APIs) — beyond the declared exceptions below
- [x] Focused on user value and business needs
- [x] Written for non-technical stakeholders, as far as a library allows
- [x] All mandatory sections completed

## Requirement Completeness

- [x] No [NEEDS CLARIFICATION] markers remain
- [x] Requirements are testable and unambiguous
- [x] Success criteria are measurable
- [x] Success criteria are technology-agnostic (no implementation details) — SC-006 names the reference board and cygnus, as the other domains do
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

- Streams, their priority, a stream stopped by its receiver, flow control and datagrams (FR-004 to
  FR-010): the capabilities of the contract, named as QUIC names them, since that is where they are
  defined
- The limits (the table *Limits*): the sizes every member of a group applies alike
- The reference board and cygnus (SC-006): the smallest machine, and the default network layer, the
  success criteria are measured on

## Notes

- Items marked incomplete require spec updates before `/speckit-clarify` or `/speckit-plan`
