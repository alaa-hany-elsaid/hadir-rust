# Changelog

All notable changes to this SDK. It follows the Hadir API v1 contract (additive changes only within v1).

## 0.2.0 (unreleased)

- Generated from API v1 1.2.0: `sendMessage` takes `fallback` and answers with `channel_used` and `fallback_reason`;
  new read calls for transfer messages, their senders and their devices (messaging scope).
- Webhook verification is unchanged; the new `message.delivery_fallback` event arrives with the same signature.

## 0.1.1 (2026-12-27)

- 0.1.1: release pipeline only, no API changes.

## 0.1.0 (2026-12-27)

- First version: commerce and messaging endpoints of API v1, request signing, safe retries with the same Idempotency-Key, typed errors, webhook verification.
