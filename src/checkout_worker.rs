use reqwest::{Client, Method, StatusCode};
use serde::Deserialize;
use serde_json::Value;
use std::env;
use std::time::Duration;

const BASE_URL: &str = "https://api.infrai.cc";

#[derive(Debug)]
pub enum InfraiError {
    MissingApiKey,
    Transport(reqwest::Error),
    Rejected { status: StatusCode, code: String, message: String },
    InvalidEnvelope(String),
}

#[derive(Debug)]
pub enum CheckoutError {
    Infrai(InfraiError),
}

impl From<InfraiError> for CheckoutError {
    fn from(error: InfraiError) -> Self {
        Self::Infrai(error)
    }
}

#[derive(Debug, Deserialize)]
struct Envelope {
    ok: bool,
    data: Option<Value>,
    error: Option<ApiError>,
    metadata: Option<Value>,
}

#[derive(Debug, Deserialize)]
struct ApiError {
    code: String,
    message: Option<String>,
}

#[derive(Clone)]
pub struct InfraiClient {
    client: Client,
    api_key: String,
    base_url: String,
}

impl InfraiClient {
    pub fn from_env() -> Result<Self, InfraiError> {
        let api_key = env::var("INFRAI_API_KEY").map_err(|_| InfraiError::MissingApiKey)?;
        Ok(Self {
            client: Client::new(),
            api_key,
            base_url: BASE_URL.to_owned(),
        })
    }

    async fn get(&self, path: &str, query: &[(&str, &str)]) -> Result<Value, InfraiError> {
        for attempt in 0..3_u32 {
            let response = self.client
                .request(Method::GET, format!("{}{}", self.base_url, path))
                .bearer_auth(&self.api_key)
                .query(query)
                .send()
                .await
                .map_err(InfraiError::Transport)?;
            let status = response.status();
            let retry_after = response.headers()
                .get(reqwest::header::RETRY_AFTER)
                .and_then(|header| header.to_str().ok())
                .and_then(|seconds| seconds.parse::<u64>().ok());
            let envelope: Envelope = response.json().await.map_err(InfraiError::Transport)?;

            if status == StatusCode::TOO_MANY_REQUESTS && attempt < 2 {
                let delay = retry_after.unwrap_or(1_u64 << attempt);
                tokio::time::sleep(Duration::from_secs(delay)).await;
                continue;
            }

            if !envelope.ok {
                let error = envelope.error.ok_or_else(|| {
                    InfraiError::InvalidEnvelope("missing error in rejected envelope".to_owned())
                })?;
                return Err(InfraiError::Rejected {
                    status,
                    code: error.code,
                    message: error.message.unwrap_or_else(|| "request rejected".to_owned()),
                });
            }

            let _metadata = envelope.metadata;
            return envelope.data.ok_or_else(|| {
                InfraiError::InvalidEnvelope("missing data in successful envelope".to_owned())
            });
        }
        Err(InfraiError::InvalidEnvelope("retry budget exhausted".to_owned()))
    }

    pub async fn experiment_setting(&self, key: &str) -> Result<Value, InfraiError> {
        self.get(&format!("/v1/flags/get_value/{key}"), &[])
            .await
    }

    pub async fn customer(&self, user_id: &str) -> Result<Value, InfraiError> {
        self.get(&format!("/v1/auth/user/get/{user_id}"), &[]).await
    }
}

#[derive(Clone, Debug)]
pub struct CheckoutInput {
    pub order_id: String,
    pub user_id: String,
    pub total_cents: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Variant {
    Control,
    Treatment,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckoutResult {
    pub order_id: String,
    pub user_id: String,
    pub variant: Variant,
    pub fulfillment_state: String,
    pub receipt: String,
    pub customer_update: String,
}

pub fn stable_variant(experiment_key: &str, user_id: &str) -> Variant {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in experiment_key.bytes().chain([b':']).chain(user_id.bytes()) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    if hash % 2 == 0 { Variant::Control } else { Variant::Treatment }
}

pub struct CheckoutService {
    infrai: InfraiClient,
    experiment_key: String,
}

impl CheckoutService {
    pub fn new(infrai: InfraiClient, experiment_key: impl Into<String>) -> Self {
        Self { infrai, experiment_key: experiment_key.into() }
    }

    pub async fn process(&self, input: CheckoutInput) -> Result<CheckoutResult, CheckoutError> {
        let (_setting, _customer) = tokio::try_join!(
            self.infrai.experiment_setting(&self.experiment_key),
            self.infrai.customer(&input.user_id),
        )?;
        let variant = stable_variant(&self.experiment_key, &input.user_id);
        let receipt = format!("receipt:{}:{}:{}", input.order_id, input.user_id, input.total_cents);
        Ok(CheckoutResult {
            order_id: input.order_id.clone(),
            user_id: input.user_id.clone(),
            variant,
            fulfillment_state: "queued".to_owned(),
            receipt,
            customer_update: format!("order {} accepted", input.order_id),
        })
    }
}
