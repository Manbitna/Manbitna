# Implementation plan: Interactive search

## Summary

Inventory school search and picker flows across web, Android and iPhone; enhance each existing search without altering its authority or data source. Debounce remote requests and cancel or disregard superseded responses. Preserve in-progress form values and provide a manual web fallback.

## Constitution check

Arabic matching, translations, RTL, tenant isolation and per-read permissions remain owned by existing search services. Add negative access tests where endpoints change. No schema, dependency, outbound sender or demo data is added. Phone implementations retain Android/iPhone parity. Respect existing request and JavaScript budgets.

## Design and validation

Use the existing htmx fragment pattern where supported. For action pickers, update only the choices, not the enclosing action form. Search clear, input composition, failed requests, out-of-order responses, focus, and existing form values need coverage. For native screens use lifecycle-aware cancellation and a short debounce. Run relevant focused tests, parity and applicable budgets; record unavailable platform/device reviews.

## Complexity tracking

No new dependency or service.
