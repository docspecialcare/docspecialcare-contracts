use soroban_sdk::{testutils::Address as _, Address};

use super::*;
use crate::{assert_care_err, CareError, LabStatus};

fn ordered(w: &World) -> u64 {
    let visit = w.specialist_visit();
    w.c.order_lab_test(
        &w.cardio,
        &visit,
        &w.lab,
        &s(&w.env, "order-1"),
        &h(&w.env, 2),
    )
}

#[test]
fn order_uses_lab_fee_and_waits_for_payment() {
    let w = setup();
    let id = ordered(&w);
    let o = w.c.get_lab_order(&id).unwrap();
    assert_eq!(o.fee, LAB_FEE);
    assert_eq!(o.status, LabStatus::AwaitingPayment);
    assert!(w.c.can_access(&s(&w.env, "order-1"), &w.lab));
}

#[test]
fn only_patient_pays_once() {
    let w = setup();
    let id = ordered(&w);
    assert_care_err!(
        w.c.try_pay_lab_order(&w.cardio, &id),
        CareError::NotParticipant
    );
    w.c.pay_lab_order(&w.patient, &id);
    assert_care_err!(
        w.c.try_pay_lab_order(&w.patient, &id),
        CareError::InvalidStatus
    );
}

#[test]
fn result_requires_payment_and_assigned_lab() {
    let w = setup();
    let e = &w.env;
    let id = ordered(&w);
    assert_care_err!(
        w.c.try_submit_lab_result(&w.lab, &id, &s(e, "res"), &h(e, 3)),
        CareError::InvalidStatus
    );
    w.c.pay_lab_order(&w.patient, &id);
    let other_lab = Address::generate(e);
    assert_care_err!(
        w.c.try_submit_lab_result(&other_lab, &id, &s(e, "res"), &h(e, 3)),
        CareError::NotParticipant
    );
    let before = w.escrow();
    w.c.submit_lab_result(&w.lab, &id, &s(e, "res"), &h(e, 3));
    assert_eq!(w.balance(&w.lab), LAB_FEE);
    assert_eq!(w.escrow(), before - LAB_FEE);
    assert_care_err!(
        w.c.try_submit_lab_result(&w.lab, &id, &s(e, "res2"), &h(e, 3)),
        CareError::InvalidStatus
    );
}

#[test]
fn only_consulting_provider_orders_from_verified_lab() {
    let w = setup();
    let e = &w.env;
    let visit = w.specialist_visit();
    assert_care_err!(
        w.c.try_order_lab_test(&w.gp, &visit, &w.lab, &s(e, "o"), &h(e, 1)),
        CareError::NotParticipant
    );
    assert_care_err!(
        w.c.try_order_lab_test(&w.cardio, &visit, &w.pharm, &s(e, "o"), &h(e, 1)),
        CareError::WrongRole
    );
}
