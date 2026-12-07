use soroban_sdk::{testutils::Address as _, Address};

use super::*;
use crate::{assert_care_err, CareError};

#[test]
fn specialist_requires_referral() {
    let w = setup();
    assert_care_err!(
        w.c.try_book_consultation(&w.patient, &w.cardio, &SLOT, &None),
        CareError::ReferralRequired
    );
    assert_care_err!(
        w.c.try_book_consultation(&w.patient, &w.cardio, &SLOT, &Some(99)),
        CareError::ReferralNotFound
    );
}

#[test]
fn referral_is_single_use() {
    let w = setup();
    let (_, referral) = w.gp_visit_with_referral();
    w.c.book_consultation(&w.patient, &w.cardio, &(SLOT + HOUR), &Some(referral));
    assert_care_err!(
        w.c.try_book_consultation(&w.patient, &w.cardio, &(SLOT + 2 * HOUR), &Some(referral)),
        CareError::ReferralUsed
    );
}

#[test]
fn referral_is_bound_to_patient_and_specialist() {
    let w = setup();
    let (_, referral) = w.gp_visit_with_referral();
    let other_patient = Address::generate(&w.env);
    w.token_admin.mint(&other_patient, &1_000);
    assert_care_err!(
        w.c.try_book_consultation(&other_patient, &w.cardio, &(SLOT + HOUR), &Some(referral)),
        CareError::ReferralMismatch
    );
    let other_spec = Address::generate(&w.env);
    w.register(&other_spec, Role::Specialist, 10);
    w.c.verify_provider(&other_spec, &true);
    assert_care_err!(
        w.c.try_book_consultation(&w.patient, &other_spec, &(SLOT + HOUR), &Some(referral)),
        CareError::ReferralMismatch
    );
}

#[test]
fn cancelling_specialist_visit_frees_referral() {
    let w = setup();
    let (_, referral) = w.gp_visit_with_referral();
    let visit =
        w.c.book_consultation(&w.patient, &w.cardio, &(SLOT + HOUR), &Some(referral));
    w.c.cancel_consultation(&w.patient, &visit);
    assert_eq!(
        w.c.get_referral(&referral).unwrap().used_by_consultation,
        None
    );
    w.c.book_consultation(&w.patient, &w.cardio, &(SLOT + 2 * HOUR), &Some(referral));
}

#[test]
fn only_consulting_provider_refers_to_verified_specialist() {
    let w = setup();
    let e = &w.env;
    let visit = w.book_gp();
    assert_care_err!(
        w.c.try_refer_to_specialist(&w.cardio, &visit, &w.cardio, &s(e, "r"), &h(e, 1)),
        CareError::NotParticipant
    );
    assert_care_err!(
        w.c.try_refer_to_specialist(&w.gp, &visit, &w.lab, &s(e, "r"), &h(e, 1)),
        CareError::WrongRole
    );
    let unverified = Address::generate(e);
    w.register(&unverified, Role::Specialist, 10);
    assert_care_err!(
        w.c.try_refer_to_specialist(&w.gp, &visit, &unverified, &s(e, "r"), &h(e, 1)),
        CareError::ProviderNotVerified
    );
}

#[test]
fn cannot_refer_from_cancelled_consultation() {
    let w = setup();
    let e = &w.env;
    let visit = w.book_gp();
    w.c.cancel_consultation(&w.patient, &visit);
    assert_care_err!(
        w.c.try_refer_to_specialist(&w.gp, &visit, &w.cardio, &s(e, "r"), &h(e, 1)),
        CareError::InvalidStatus
    );
}

#[test]
fn referral_letter_access() {
    let w = setup();
    let e = &w.env;
    w.gp_visit_with_referral();
    let rec = w.c.get_record(&s(e, "ref-1")).unwrap();
    assert_eq!(rec.kind, crate::RecordKind::ReferralLetter);
    for who in [&w.patient, &w.gp, &w.cardio] {
        assert!(w.c.can_access(&s(e, "ref-1"), who));
    }
    assert!(!w.c.can_access(&s(e, "ref-1"), &w.lab));
}
