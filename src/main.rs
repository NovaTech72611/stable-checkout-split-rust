use checkout_split_service::checkout_worker::{CheckoutInput, CheckoutService, InfraiClient};

#[tokio::main]
async fn main() {
    let experiment_key = std::env::var("INFRAI_FLAG_KEY")
        .ok()
        .filter(|key| !key.trim().is_empty())
        .expect("set INFRAI_FLAG_KEY to an existing flag key provisioned by your operator");
    let mut args = std::env::args().skip(1);
    let order_id = args.next().unwrap_or_else(|| "order-1042".to_owned());
    let user_id = args.next().unwrap_or_else(|| "user-42".to_owned());
    let total_cents = args.next().and_then(|value| value.parse().ok()).unwrap_or(2599);

    let client = InfraiClient::from_env().expect("set INFRAI_API_KEY before running this command");
    let service = CheckoutService::new(client, experiment_key);
    match service.process(CheckoutInput { order_id, user_id, total_cents }).await {
        Ok(result) => println!("{:?}", result),
        Err(error) => eprintln!("checkout rejected: {:?}", error),
    }
}
