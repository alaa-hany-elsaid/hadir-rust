# Changelog

All notable changes to this SDK. It follows the Hadir API v1 contract (additive changes only within v1).

## 0.2.0 (2027-01-01)

- The automation key («مفتاح الأتمتة», bearer only): `Client::automation(key)` sends no signature; a key with its signing secret signs as before. One client type for both.
- Fallback send (`fallback: true` on send message) and the bank-transfer message reads (`list_transfer_messages`, `get_transfer_message`, `list_transfer_senders`, `list_transfer_devices`), from the current contract.
- The Accounting API's part payments (`amount_exceeds_due`, the invoice after the payment) and `latest` for the newest events, from the current contract; the README example uses an Odoo id (digits).
- New: the Accounting API (10 endpoints): connections, customers, balance, invoices, payments, changes and events from Odoo, ERPNext, Daftra, Qoyod and Zoho Books, and recording a payment on an invoice (writes work for Odoo and ERPNext only, for now). Pass your own idempotency key for a payment and reuse it on a retry. New error codes: `connection_unavailable`, `not_supported`, `write_not_supported`, `idempotency_key_required`, `payment_refused`, `system_unavailable`.
- Carts need no consent value (like Salla and Zid): `consent` in the cart type is optional and deprecated (the API accepts and ignores it), and `consent_required` is gone from the error codes. Hadir applies opt-outs, quiet hours, one reminder a day and three a week, and WhatsApp's 24-hour window itself.

## 0.1.1 (2026-12-27)

- 0.1.1: release pipeline only, no API changes.

## 0.1.0 (2026-12-27)

- First version: commerce and messaging endpoints of API v1, request signing, safe retries with the same Idempotency-Key, typed errors, webhook verification.
