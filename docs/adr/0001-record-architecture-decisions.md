# 0001. Record architecture decisions

- Status: Accepted
- Date: 2026-12-16

## Context

skyview is a small component with decisions that cut across the code (renderer, test strategy, data, licences). The reasons will be forgotten unless written down, and the repository is public.

## Decision

Significant decisions are recorded as short ADRs in `docs/adr/`, numbered sequentially, in Markdown, copied from [template.md](template.md). Every ADR has the headings Status/Date, Context, Decision, Alternatives considered and Consequences (`scripts/check-docs.mjs` checks it). An accepted ADR is never rewritten: a later one supersedes it and both link to each other. The process is in [contributing](../guide/contributing.md).

## Alternatives considered

- Notes in the README or the pull requests: not found again later, not reviewed together with the code.

## Consequences

A little overhead per decision. A new contributor can read why things are as they are.
