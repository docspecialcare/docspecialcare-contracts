use soroban_sdk::{testutils::Address as _, vec, Address, Env};

use super::*;
use crate::{assert_care_err, CareError};

#[test]
fn constructor_sets_config() {
    let w = setup();
    assert_eq!(w.c.admin(), w.admin);
    assert!(!w.c.auto_verify());
    assert!(w.c.is_token_allowed(&w.token.address));
    assert_eq!(w.c.version(), crate::CONTRACT_VERSION);
}

#[test]
fn new_providers_start_unverified_unless_auto_verify() {
    let w = setup();
    let doc = Address::generate(&w.env);
    w.register(&doc, Role::Physician, 10);
    assert!(!w.c.get_provider(&doc).unwrap().verified);

    w.c.set_auto_verify(&true);
    let doc2 = Address::generate(&w.env);
    w.register(&doc2, Role::Physician, 10);
    assert!(w.c.get_provider(&doc2).unwrap().verified);
}

#[test]
fn changing_role_drops_verification() {
    let w = setup();
    w.register(&w.gp, Role::Physician, 50);
    assert!(
        w.c.get_provider(&w.gp).unwrap().verified,
        "same role keeps verification"
    );
    w.register(&w.gp, Role::Specialist, 50);
    assert!(!w.c.get_provider(&w.gp).unwrap().verified);
}

#[test]
fn registration_validates_input() {
    let w = setup();
    let e = &w.env;
    let doc = Address::generate(e);
    let bad_name = w.c.try_register_provider(
        &doc,
        &Role::Physician,
        &s(e, ""),
        &s(e, "x"),
        &s(e, "x"),
        &w.token.address,
        &10,
    );
    assert_care_err!(bad_name, CareError::InvalidInput);
    let neg_fee = w.c.try_register_provider(
        &doc,
        &Role::Physician,
        &s(e, "Dr"),
        &s(e, "x"),
        &s(e, "x"),
        &w.token.address,
        &-1,
    );
    assert_care_err!(neg_fee, CareError::InvalidInput);
    let bad_token = w.c.try_register_provider(
        &doc,
        &Role::Physician,
        &s(e, "Dr"),
        &s(e, "x"),
        &s(e, "x"),
        &Address::generate(e),
        &10,
    );
    assert_care_err!(bad_token, CareError::TokenNotAllowed);
}

#[test]
fn disallowed_token_blocks_new_bookings_but_settles_old_ones() {
    let w = setup();
    let id = w.book_gp();
    w.c.set_token_allowed(&w.token.address, &false);
    assert_care_err!(
        w.c.try_book_consultation(&w.patient, &w.gp, &(SLOT + HOUR), &None),
        CareError::TokenNotAllowed
    );
    w.c.cancel_consultation(&w.patient, &id);
    assert_eq!(w.balance(&w.patient), PATIENT_FUNDS);
}

#[test]
fn list_providers_filters_and_pages() {
    let w = setup();
    assert_eq!(w.c.provider_count(), 4);
    assert_eq!(w.c.list_providers(&None, &true, &0, &10).len(), 4);
    let specs = w.c.list_providers(&Some(Role::Specialist), &true, &0, &10);
    assert_eq!(specs.len(), 1);
    assert_eq!(specs.get(0).unwrap().account, w.cardio);
    let unverified = Address::generate(&w.env);
    w.register(&unverified, Role::Specialist, 1);
    assert_eq!(
        w.c.list_providers(&Some(Role::Specialist), &true, &0, &10)
            .len(),
        1
    );
    assert_eq!(
        w.c.list_providers(&Some(Role::Specialist), &false, &0, &10)
            .len(),
        2
    );
    assert_eq!(w.c.list_providers(&None, &false, &3, &10).len(), 2);
}

#[test]
fn verify_unknown_provider_fails() {
    let w = setup();
    assert_care_err!(
        w.c.try_verify_provider(&Address::generate(&w.env), &true),
        CareError::ProviderNotFound
    );
}

#[test]
#[should_panic]
fn admin_functions_need_admin_auth() {
    let env = Env::default();
    let admin = Address::generate(&env);
    let id = env.register(
        DocSpecialCare,
        (&admin, false, vec![&env] as soroban_sdk::Vec<Address>),
    );
    let c = DocSpecialCareClient::new(&env, &id);
    // no mocked auths: the admin's signature is missing
    c.set_auto_verify(&true);
}
