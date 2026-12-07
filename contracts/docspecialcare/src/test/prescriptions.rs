use soroban_sdk::{testutils::Address as _, Address};

use super::*;
use crate::{assert_care_err, CareError, RxStatus};

const PRICE: i128 = 150;

fn issued(w: &World) -> u64 {
    let visit = w.specialist_visit();
    w.c.issue_prescription(&w.cardio, &visit, &s(&w.env, "rx-1"), &h(&w.env, 4), &30)
}

fn paid(w: &World) -> u64 {
    let rx = issued(w);
    w.c.assign_pharmacy(&w.patient, &rx, &w.pharm);
    w.c.quote_prescription(&w.pharm, &rx, &w.token.address, &PRICE);
    w.c.pay_prescription(&w.patient, &rx);
    rx
}

fn second_pharmacy(w: &World) -> Address {
    let p = Address::generate(&w.env);
    w.register(&p, Role::Pharmacy, 0);
    w.c.verify_provider(&p, &true);
    p
}

#[test]
fn dispensed_exactly_once() {
    let w = setup();
    let rx = paid(&w);
    w.c.dispense_prescription(&w.pharm, &rx);
    assert_care_err!(
        w.c.try_dispense_prescription(&w.pharm, &rx),
        CareError::AlreadyDispensed
    );
    assert_eq!(w.balance(&w.pharm), PRICE);
}

#[test]
fn cannot_dispense_unpaid_or_as_other_pharmacy() {
    let w = setup();
    let rx = issued(&w);
    w.c.assign_pharmacy(&w.patient, &rx, &w.pharm);
    assert_care_err!(
        w.c.try_dispense_prescription(&w.pharm, &rx),
        CareError::InvalidStatus
    );
    w.c.quote_prescription(&w.pharm, &rx, &w.token.address, &PRICE);
    w.c.pay_prescription(&w.patient, &rx);
    let other = second_pharmacy(&w);
    assert_care_err!(
        w.c.try_dispense_prescription(&other, &rx),
        CareError::NotParticipant
    );
}

#[test]
fn pay_requires_quote() {
    let w = setup();
    let rx = issued(&w);
    w.c.assign_pharmacy(&w.patient, &rx, &w.pharm);
    assert_care_err!(
        w.c.try_pay_prescription(&w.patient, &rx),
        CareError::InvalidStatus
    );
}

#[test]
fn only_patient_assigns_and_pays() {
    let w = setup();
    let rx = issued(&w);
    assert_care_err!(
        w.c.try_assign_pharmacy(&w.cardio, &rx, &w.pharm),
        CareError::NotParticipant
    );
    w.c.assign_pharmacy(&w.patient, &rx, &w.pharm);
    w.c.quote_prescription(&w.pharm, &rx, &w.token.address, &PRICE);
    assert_care_err!(
        w.c.try_pay_prescription(&w.pharm, &rx),
        CareError::NotParticipant
    );
}

#[test]
fn reassigning_pharmacy_moves_access_and_clears_quote() {
    let w = setup();
    let e = &w.env;
    let rx = issued(&w);
    w.c.assign_pharmacy(&w.patient, &rx, &w.pharm);
    w.c.quote_prescription(&w.pharm, &rx, &w.token.address, &PRICE);
    let other = second_pharmacy(&w);
    w.c.assign_pharmacy(&w.patient, &rx, &other);
    assert!(!w.c.can_access(&s(e, "rx-1"), &w.pharm));
    assert!(w.c.can_access(&s(e, "rx-1"), &other));
    let p = w.c.get_prescription(&rx).unwrap();
    assert_eq!(p.status, RxStatus::Issued);
    assert_eq!(p.price, None);
    assert_care_err!(
        w.c.try_quote_prescription(&w.pharm, &rx, &w.token.address, &PRICE),
        CareError::NotParticipant
    );
}

#[test]
fn cannot_reassign_after_payment() {
    let w = setup();
    let rx = paid(&w);
    let other = second_pharmacy(&w);
    assert_care_err!(
        w.c.try_assign_pharmacy(&w.patient, &rx, &other),
        CareError::InvalidStatus
    );
}

#[test]
fn expired_prescription_cannot_be_assigned_or_paid() {
    let w = setup();
    let rx = issued(&w);
    w.c.assign_pharmacy(&w.patient, &rx, &w.pharm);
    w.c.quote_prescription(&w.pharm, &rx, &w.token.address, &PRICE);
    let expires = w.c.get_prescription(&rx).unwrap().expires_at;
    w.set_time(expires);
    assert_care_err!(
        w.c.try_pay_prescription(&w.patient, &rx),
        CareError::PrescriptionExpired
    );
    assert_care_err!(
        w.c.try_assign_pharmacy(&w.patient, &rx, &w.pharm),
        CareError::PrescriptionExpired
    );
}

#[test]
fn validity_bounds() {
    let w = setup();
    let e = &w.env;
    let visit = w.specialist_visit();
    assert_care_err!(
        w.c.try_issue_prescription(&w.cardio, &visit, &s(e, "a"), &h(e, 1), &0),
        CareError::InvalidInput
    );
    assert_care_err!(
        w.c.try_issue_prescription(&w.cardio, &visit, &s(e, "a"), &h(e, 1), &366),
        CareError::InvalidInput
    );
    assert_care_err!(
        w.c.try_issue_prescription(&w.gp, &visit, &s(e, "a"), &h(e, 1), &30),
        CareError::NotParticipant
    );
}

#[test]
fn quote_must_use_allowed_token() {
    let w = setup();
    let rx = issued(&w);
    w.c.assign_pharmacy(&w.patient, &rx, &w.pharm);
    let random_token = Address::generate(&w.env);
    assert_care_err!(
        w.c.try_quote_prescription(&w.pharm, &rx, &random_token, &PRICE),
        CareError::TokenNotAllowed
    );
    assert_care_err!(
        w.c.try_quote_prescription(&w.pharm, &rx, &w.token.address, &-1),
        CareError::InvalidInput
    );
}
