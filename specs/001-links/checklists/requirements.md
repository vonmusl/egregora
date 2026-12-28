# Specification Quality Checklist: Links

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
- [x] Success criteria are technology-agnostic (no implementation details)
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

- Ed25519 (FR-002, the table *The contract*): the key that names a link's peer, the only signature algorithm egregora allows
- The deterministic encoding of RFC 8949 (FR-009): the bytes every message crosses the link in
- cygnus and its members' protocol (FR-012, Assumptions): the default network layer egregora ships an adapter for
- Streams, a stream its receiver stops, flow control, datagrams, round-trip times and classes of path (the table *The contract*): the capabilities a network layer may give, named so an adapter knows what to declare
- The limits (the table *Limits*): security parameters every member applies to its links

## Notes

- Items marked incomplete require spec updates before `/speckit-clarify` or `/speckit-plan`
