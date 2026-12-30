# Changelog

All notable changes to this SDK. It follows the Hadir API v1 contract (additive changes only within v1).

## Unreleased

- Carts need no consent value (like Salla and Zid): `consent` in the cart type is optional and deprecated (the API accepts and ignores it), and `consent_required` is gone from the error codes. Hadir applies opt-outs, quiet hours, one reminder a day and three a week, and WhatsApp's 24-hour window itself.

## 0.1.1 (2026-12-27)

- 0.1.1: release pipeline only, no API changes.

## 0.1.0 (2026-12-27)

- First version: commerce and messaging endpoints of API v1, request signing, safe retries with the same Idempotency-Key, typed errors, webhook verification.
