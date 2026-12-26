//! cargo run --example quickstart   (HADIR_KEY and HADIR_SECRET in the environment)
use hadirchat::Client;

#[tokio::main]
async fn main() -> Result<(), hadirchat::Error> {
    let mut b = Client::builder(std::env::var("HADIR_KEY").unwrap_or_default(), std::env::var("HADIR_SECRET").unwrap_or_default());
    if let Ok(u) = std::env::var("HADIR_BASE_URL") {
        b = b.base_url(u);
    }
    let hadir = b.build();
    println!("{:?}", hadir.commerce().commerce_ping(None).await?);
    let answer = hadir
        .commerce()
        .put_order(
            "A-1001",
            &serde_json::json!({
                "number": "A-1001", "status": "processing", "currency": "SAR", "totals": {"total": "120.00"},
                "payment": {"method": "cod", "status": "unpaid"},
                "customer": {"id": "c-9", "name": "سارة العتيبي", "phone": "+966555000111"},
                "items": [{"id": "l1", "name": "عطر عود ملكي 100 مل", "quantity": 1, "price": "100.00"}]
            }),
            Some("order-A-1001-v1"),
        )
        .await?;
    println!("{:?}", answer);
    Ok(())
}
