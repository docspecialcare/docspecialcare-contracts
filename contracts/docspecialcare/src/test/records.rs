use soroban_sdk::{testutils::Address as _, Address};

use super::*;
use crate::{assert_care_err, CareError, RecordKind};

#[test]
fn patient_upload_and_sharing() {
    let w = setup();
    let e = &w.env;
    let id = s(e, "upload-1");
    w.c.add_record(
        &w.patient,
        &id,
        &w.patient,
        &RecordKind::PatientUpload,
        &h(e, 9),
        &None,
    );
    assert!(w.c.can_access(&id, &w.patient));
    assert!(!w.c.can_access(&id, &w.gp));

    w.c.grant_access(&w.patient, &id, &w.gp);
    assert!(w.c.can_access(&id, &w.gp));
    assert_eq!(w.c.records_for(&w.gp, &0, &10).len(), 1);

    w.c.revoke_access(&w.patient, &id, &w.gp);
    assert!(!w.c.can_access(&id, &w.gp));
    assert_eq!(w.c.records_for(&w.gp, &0, &10).len(), 0);

    // granting again after a revoke works and does not duplicate the index
    w.c.grant_access(&w.patient, &id, &w.gp);
    assert_eq!(w.c.records_for(&w.gp, &0, &10).len(), 1);
    assert_eq!(w.c.record_index_len(&w.gp), 1);
}

#[test]
fn only_patient_controls_access() {
    let w = setup();
    let e = &w.env;
    let id = s(e, "upload-1");
    w.c.add_record(
        &w.patient,
        &id,
        &w.patient,
        &RecordKind::PatientUpload,
        &h(e, 9),
        &None,
    );
    assert_care_err!(
        w.c.try_grant_access(&w.gp, &id, &w.lab),
        CareError::NotParticipant
    );
    assert_care_err!(
        w.c.try_revoke_access(&w.gp, &id, &w.patient),
        CareError::NotParticipant
    );
    assert_care_err!(
        w.c.try_revoke_access(&w.patient, &id, &w.patient),
        CareError::CannotRevokePatient
    );
    assert_care_err!(
        w.c.try_grant_access(&w.patient, &s(e, "nope"), &w.gp),
        CareError::RecordNotFound
    );
}

#[test]
fn record_ids_are_unique_and_bounded() {
    let w = setup();
    let e = &w.env;
    let id = s(e, "upload-1");
    w.c.add_record(
        &w.patient,
        &id,
        &w.patient,
        &RecordKind::PatientUpload,
        &h(e, 9),
        &None,
    );
    assert_care_err!(
        w.c.try_add_record(
            &w.patient,
            &id,
            &w.patient,
            &RecordKind::PatientUpload,
            &h(e, 9),
            &None
        ),
        CareError::RecordExists
    );
    assert_care_err!(
        w.c.try_add_record(
            &w.patient,
            &s(e, ""),
            &w.patient,
            &RecordKind::PatientUpload,
            &h(e, 9),
            &None
        ),
        CareError::InvalidInput
    );
    let long = "x".repeat(65);
    assert_care_err!(
        w.c.try_add_record(
            &w.patient,
            &s(e, &long),
            &w.patient,
            &RecordKind::PatientUpload,
            &h(e, 9),
            &None
        ),
        CareError::InvalidInput
    );
}

#[test]
fn provider_notes_need_own_consultation() {
    let w = setup();
    let e = &w.env;
    let visit = w.book_gp();
    w.c.add_record(
        &w.gp,
        &s(e, "note-1"),
        &w.patient,
        &RecordKind::ConsultNote,
        &h(e, 5),
        &Some(visit),
    );
    assert!(w.c.can_access(&s(e, "note-1"), &w.gp));
    assert!(w.c.can_access(&s(e, "note-1"), &w.patient));

    assert_care_err!(
        w.c.try_add_record(
            &w.cardio,
            &s(e, "note-2"),
            &w.patient,
            &RecordKind::ConsultNote,
            &h(e, 5),
            &Some(visit)
        ),
        CareError::NotParticipant
    );
    assert_care_err!(
        w.c.try_add_record(
            &w.gp,
            &s(e, "note-3"),
            &w.patient,
            &RecordKind::ConsultNote,
            &h(e, 5),
            &None
        ),
        CareError::InvalidInput
    );
    // providers cannot write uploads on a patient's behalf
    assert_care_err!(
        w.c.try_add_record(
            &w.gp,
            &s(e, "up"),
            &w.patient,
            &RecordKind::PatientUpload,
            &h(e, 5),
            &None
        ),
        CareError::NotParticipant
    );
    // kinds with dedicated flows are refused here
    assert_care_err!(
        w.c.try_add_record(
            &w.gp,
            &s(e, "lr"),
            &w.patient,
            &RecordKind::LabResult,
            &h(e, 5),
            &Some(visit)
        ),
        CareError::WrongRecordKind
    );
}

#[test]
fn viewer_list_is_capped() {
    let w = setup();
    let e = &w.env;
    let id = s(e, "upload-1");
    w.c.add_record(
        &w.patient,
        &id,
        &w.patient,
        &RecordKind::PatientUpload,
        &h(e, 9),
        &None,
    );
    // the patient already holds one of the slots
    for _ in 1..crate::records::MAX_VIEWERS {
        w.c.grant_access(&w.patient, &id, &Address::generate(e));
    }
    assert_care_err!(
        w.c.try_grant_access(&w.patient, &id, &Address::generate(e)),
        CareError::TooManyViewers
    );
}

#[test]
fn encryption_keys_are_published_per_account() {
    let w = setup();
    assert_eq!(w.c.get_encryption_key(&w.patient), None);
    w.c.set_encryption_key(&w.patient, &h(&w.env, 7));
    assert_eq!(w.c.get_encryption_key(&w.patient), Some(h(&w.env, 7)));
}
