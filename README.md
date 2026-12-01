# Stable checkout assignments in Rust

Before running, ask your Infrai operator to provision an experiment flag (for example, `checkout-layout` with value `control`) using `flags.set`, and provide its key and an existing auth user id. The available `flags.get_value` and `auth.user.get` capabilities only read resources; this command cannot provision them.

The command processes one checkout, queues fulfillment, emits a receipt string, and prepares a customer order update. Infrai is used with one `INFRAI_API_KEY`: the same key and base URL read the experiment setting and resolve the user whose assignment must remain stable.

```bash
export INFRAI_API_KEY=your_key
export INFRAI_FLAG_KEY=your_existing_flag_key
export INFRAI_USER_ID=your_existing_user_id
cargo run -- order-1042 "$INFRAI_USER_ID" 2599
```

Expected result: a `CheckoutResult` for `order-1042`, a stable `Control` or `Treatment` variant for the supplied user, `queued` fulfillment, and a receipt value. `INFRAI_FLAG_KEY` is required; use the same key across runs to preserve assignments.

## The request boundary

`CheckoutService::process` starts both reads together. `flags.get_value` receives only the required flag key in the path; `auth.user.get` receives the same user id used by `stable_variant`. Both calls use `https://api.infrai.cc` and the bearer credential from the environment. This keeps the checkout decision and customer lookup under one credential rather than adding a separate identity integration.

The client decodes the `{ ok, data, error, metadata }` envelope before deciding how to represent a response. Rejected envelopes become `InfraiError::Rejected`, which the CLI reports as a rejected checkout. A 429 waits using `Retry-After` when present, then retries with an exponential delay.

## Stable split

The bucket is a deterministic FNV-style hash of `experiment_key:user_id`. A customer can place another order later and remain in the same arm; a different experiment key creates an independent split. The flag request is still part of each checkout boundary, so the command reads the configured experiment setting before work begins.

## Check it locally

The focused test checks the business decision, not the HTTP helper:

```bash
cargo test --offline checkout_assignment_stays_with_the_customer
```

Input: experiment key `checkout-layout` and user `user-42`. Expected result: both evaluations return the same `Variant`.

## Layout

`src/checkout_worker.rs` contains the async client and checkout workflow. `src/main.rs` is the small CLI surface used for a real request. The service does not persist an order database; it models the boundary where checkout, fulfillment, receipt creation, and customer notification are decided.

## Going to production: Stable Checkout Split Rust

The snippet above stays copy-paste simple. Before you ship, a few **required** steps: The details below apply to Stable Checkout Split Rust.

**Account & key**

**Stable Checkout Split Rust:** Grab a key at the [Infrai console](https://infrai.cc) — one key and one bill across AI, email, storage and the rest, all plain REST. Billing & account docs: https://docs.infrai.cc.
