# Hadir Chat Rust SDK

Official Rust SDK for the [Hadir Chat API v1](https://hadir.chat/en/developers): commerce (your own store or system) and
messaging (automation). Async (`reqwest` with rustls, `serde`). It signs every request, retries writes safely with the
same `Idempotency-Key`, and verifies the callbacks and events Hadir sends you.

- Docs: <https://hadir.chat/en/developers> (Arabic: <https://hadir.chat/ar/developers>)
- Contract: `spec/hadir-v1.openapi.yaml` (the frozen `api-v1` contract; methods and models are generated from it)

## Install

```toml
[dependencies]
hadirchat = "0.1"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }
serde_json = "1"
```

## Use

```rust
let hadir = hadirchat::Client::new(std::env::var("HADIR_KEY")?, std::env::var("HADIR_SECRET")?);

let answer = hadir.commerce().put_order("A-1001", &serde_json::json!({
    "status": "processing",
    "customer": { "name": "سارة العتيبي", "phone": "+966555000111" }
}), Some("order-A-1001-v1")).await?;
let order: hadirchat::models::Order = serde_json::from_value(answer["order"].clone())?;

hadir.messaging().send_message(&serde_json::json!({ "conversation_id": 1842, "text": "أهلًا سارة، طلبك خرج للتوصيل اليوم." }), None).await?;
```

## Automation key or signed key

```rust
// An automation key («مفتاح الأتمتة», Settings → API keys): bearer only, nothing is signed.
let auto = Client::automation(std::env::var("HADIR_KEY")?);

// A messaging, commerce or accounting key with its signing secret: every call is signed.
let signed = Client::new(std::env::var("HADIR_KEY")?, std::env::var("HADIR_SECRET")?);
```

## Fallback send and transfer messages

```rust
// When WhatsApp's 24-hour window is closed and there is no template, ask for another channel.
hadir.messaging().send_message(&json!({"conversation_id": 1842, "text": "طلبك جاهز.", "fallback": true}), None).await?;

// Bank-transfer messages read by Hadir (needs the transfer_messages permission on the key).
let page = hadir.messaging().list_transfer_messages(&[("limit", "20".to_string())]).await?;
```

## Accounting

Read invoices, balances and payments from the accounting systems connected to Hadir (Odoo, ERPNext, Daftra, Qoyod, Zoho Books) with an **accounting** key, and record a payment on an invoice with a write key. **Writes work for Odoo and ERPNext only, for now.**

```rust
let conns = hadir.accounting().list_accounting_connections().await?;
// pick the Odoo or ERPNext connection from conns, then:
let balance = hadir.accounting().get_accounting_balance(&conn_id, &customer_id).await?;

// Always pass your own idempotency key for a payment, and reuse it on a retry:
// a 503 system_unavailable means it may have been written.
hadir.accounting().record_accounting_payment(&conn_id, "881",
    &serde_json::json!({"amount_minor": 35000, "currency": "SAR", "reference": "FT2612300001"}), Some("bank-FT2612300001")).await?;
```

A payment may be any part of the open amount: more than it is refused as `payment_refused` with `details.reason` `amount_exceeds_due` and the open amount in `details.amount_due`. The answer also carries the invoice after the payment (`status`, `amount_due`). A retry with the same key returns the first answer unchanged. Events: `after` to page on from where you stopped, or `latest` for the newest N. Odoo, Zoho Books, Qoyod and Daftra ids are digits; an ERPNext id is the document name.

Docs: <https://hadir.chat/en/developers/accounting>

## Errors

Refusals return `hadirchat::Error`. Branch on `code` (`validation_failed`, `outside_window`, `template_daily_cap`, …);
`details`, `message_ar`, `message_en` and `retry_after` carry the rest. Every code: <https://hadir.chat/en/developers/errors>.

## Retries

Writes always carry an `Idempotency-Key` (yours, or one per call). Network errors, `409`, `429` and `5xx` are retried up
to 3 times (`max_retries`), with growing waits and `Retry-After`, signed again each time with the same key.

## Webhooks

```rust
let event = hadirchat::construct_event(&raw_body, timestamp_header, signature_header, &webhook_secret)?;
// Drop repeats by the X-Hadir-Delivery header.
```

## بالعربية

مكتبة رسمية لواجهة حاضر البرمجية (الإصدار الأول): التجارة (متجرك أو نظامك الخاص) والمراسلة (الأتمتة) والمحاسبة (الفواتير والأرصدة والدفعات؛ الكتابة حاليًا في Odoo وERPNext فقط). توقّع كل استدعاء،
وتعيد محاولة عمليات الكتابة بأمان بقيمة `Idempotency-Key` نفسها، وتتحقق من الإشعارات الراجعة والأحداث التي يرسلها حاضر.

- التوثيق بالعربية: <https://hadir.chat/ar/developers>
- كل رموز الأخطاء وطريقة حلها: <https://hadir.chat/ar/developers/errors>

## License

MIT
