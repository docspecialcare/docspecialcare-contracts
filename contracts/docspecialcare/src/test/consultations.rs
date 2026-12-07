use soroban_sdk::{testutils::Address as _, Address};

use super::*;
use crate::{assert_care_err, CareError, ConsultStatus};

#[test]
fn booking_escrows_exact_fee() {
    let w = setup();
    let id = w.book_gp();
    let c = w.c.get_consultation(&id).unwrap();
    assert_eq!(c.fee, GP_FEE);
    assert_eq!(c.status, ConsultStatus::Booked);
    assert_eq!(w.escrow(), GP_FEE);
}

#[test]
fn slot_cannot_be_double_booked() {
    let w = setup();
    w.book_gp();
    let other = Address::generate(&w.env);
    w.token_admin.mint(&other, &1_000);
    assert_care_err!(
        w.c.try_book_consultation(&other, &w.gp, &SLOT, &None),
        CareError::SlotTaken
    );
}

#[test]
fn slot_must_be_in_future() {
    let w = setup();
    assert_care_err!(
        w.c.try_book_consultation(&w.patient, &w.gp, &NOW, &None),
        CareError::SlotInPast
    );
}

#[test]
fn cannot_book_unverified_or_non_clinical_provider() {
    let w = setup();
    let doc = Address::generate(&w.env);
    w.register(&doc, Role::Physician, 10);
    assert_care_err!(
        w.c.try_book_consultation(&w.patient, &doc, &SLOT, &None),
        CareError::ProviderNotVerified
    );
    assert_care_err!(
        w.c.try_book_consultation(&w.patient, &w.lab, &SLOT, &None),
        CareError::WrongRole
    );
    let stranger = Address::generate(&w.env);
    assert_care_err!(
        w.c.try_book_consultation(&w.patient, &stranger, &SLOT, &None),
        CareError::ProviderNotFound
    );
}

#[test]
fn cannot_book_yourself() {
    let w = setup();
    w.token_admin.mint(&w.gp, &1_000);
    assert_care_err!(
        w.c.try_book_consultation(&w.gp, &w.gp, &SLOT, &None),
        CareError::SelfDealing
    );
}

#[test]
fn only_provider_completes_and_not_before_slot() {
    let w = setup();
    let id = w.book_gp();
    assert_care_err!(
        w.c.try_complete_consultation(&w.gp, &id),
        CareError::TooEarly
    );
    w.set_time(SLOT);
    assert_care_err!(
        w.c.try_complete_consultation(&w.patient, &id),
        CareError::NotParticipant
    );
    w.c.complete_consultation(&w.gp, &id);
    assert_care_err!(
        w.c.try_complete_consultation(&w.gp, &id),
        CareError::InvalidStatus
    );
    assert_eq!(w.balance(&w.gp), GP_FEE);
}

#[test]
fn patient_cancels_before_slot_for_full_refund() {
    let w = setup();
    let id = w.book_gp();
    w.c.cancel_consultation(&w.patient, &id);
    assert_eq!(w.balance(&w.patient), PATIENT_FUNDS);
    assert_eq!(w.escrow(), 0);
    assert!(!w.c.is_slot_booked(&w.gp, &SLOT));
    // the freed slot can be booked again
    w.book_gp();
}

#[test]
fn patient_cannot_cancel_during_window_but_can_after_no_show() {
    let w = setup();
    let id = w.book_gp();
    w.set_time(SLOT + HOUR);
    assert_care_err!(
        w.c.try_cancel_consultation(&w.patient, &id),
        CareError::CancelWindowClosed
    );
    w.set_time(SLOT + crate::consultations::NO_SHOW_GRACE_SECS);
    w.c.cancel_consultation(&w.patient, &id);
    assert_eq!(w.balance(&w.patient), PATIENT_FUNDS);
}

#[test]
fn provider_can_cancel_any_time_and_stranger_cannot() {
    let w = setup();
    let id = w.book_gp();
    w.set_time(SLOT + HOUR);
    let stranger = Address::generate(&w.env);
    assert_care_err!(
        w.c.try_cancel_consultation(&stranger, &id),
        CareError::NotParticipant
    );
    w.c.cancel_consultation(&w.gp, &id);
    assert_eq!(w.balance(&w.patient), PATIENT_FUNDS);
    assert_care_err!(
        w.c.try_cancel_consultation(&w.gp, &id),
        CareError::InvalidStatus
    );
}

#[test]
fn booking_requires_patient_auth() {
    let w = setup();
    w.book_gp();
    let auths = w.env.auths();
    assert_eq!(auths.len(), 1);
    assert_eq!(auths[0].0, w.patient);
}

#[test]
fn booked_slots_lists_only_open_bookings() {
    let w = setup();
    let a = w.book_gp();
    w.c.book_consultation(&w.patient, &w.gp, &(SLOT + HOUR), &None);
    w.c.cancel_consultation(&w.patient, &a);
    let slots = w.c.booked_slots(&w.gp);
    assert_eq!(slots.len(), 1);
    assert_eq!(slots.get(0).unwrap(), SLOT + HOUR);
}

#[test]
fn consultations_for_pages_newest_first() {
    let w = setup();
    for i in 0..5u64 {
        w.c.book_consultation(&w.patient, &w.gp, &(SLOT + i * HOUR), &None);
    }
    let page = w.c.consultations_for(&w.patient, &0, &2);
    assert_eq!(page.len(), 2);
    assert_eq!(page.get(0).unwrap().id, 5);
    let page = w.c.consultations_for(&w.patient, &4, &10);
    assert_eq!(page.len(), 1);
    assert_eq!(page.get(0).unwrap().id, 1);
}
