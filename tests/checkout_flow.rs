use checkout_split_service::checkout_worker::{stable_variant, Variant};

#[test]
fn checkout_assignment_stays_with_the_customer() {
    let first = stable_variant("checkout-layout", "user-42");
    let repeat = stable_variant("checkout-layout", "user-42");

    assert_eq!(first, repeat);
    assert!(matches!(first, Variant::Control | Variant::Treatment));
}
