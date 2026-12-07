use super::*;
use crate::{ConsultStatus, LabStatus, RxStatus};

/// The whole care pathway, checking every escrow movement along the way.
#[test]
fn full_patient_journey() {
    let w = setup();
    let e = &w.env;

    // 1. Patient books the GP; the fee sits in escrow.
    let gp_visit = w.book_gp();
    assert_eq!(w.balance(&w.patient), PATIENT_FUNDS - GP_FEE);
    assert_eq!(w.escrow(), GP_FEE);
    assert!(w.c.is_slot_booked(&w.gp, &SLOT));

    // 2. GP sees the patient, is paid, and refers to cardiology.
    w.set_time(SLOT);
    w.c.complete_consultation(&w.gp, &gp_visit);
    assert_eq!(w.balance(&w.gp), GP_FEE);
    assert_eq!(w.escrow(), 0);
    let referral =
        w.c.refer_to_specialist(&w.gp, &gp_visit, &w.cardio, &s(e, "ref-1"), &h(e, 1));
    assert!(w.c.can_access(&s(e, "ref-1"), &w.cardio));

    // 3. Patient books the cardiologist with the referral.
    let sp_slot = SLOT + DAY;
    let sp_visit =
        w.c.book_consultation(&w.patient, &w.cardio, &sp_slot, &Some(referral));
    assert_eq!(
        w.c.get_referral(&referral).unwrap().used_by_consultation,
        Some(sp_visit)
    );
    assert_eq!(w.escrow(), CARDIO_FEE);

    // 4. Cardiologist orders a test; patient pays; lab posts the result.
    w.set_time(sp_slot);
    let order =
        w.c.order_lab_test(&w.cardio, &sp_visit, &w.lab, &s(e, "lab-order-1"), &h(e, 2));
    w.c.pay_lab_order(&w.patient, &order);
    assert_eq!(w.escrow(), CARDIO_FEE + LAB_FEE);
    w.c.submit_lab_result(&w.lab, &order, &s(e, "lab-result-1"), &h(e, 3));
    assert_eq!(
        w.c.get_lab_order(&order).unwrap().status,
        LabStatus::ResultReady
    );
    assert_eq!(w.balance(&w.lab), LAB_FEE);
    assert!(w.c.can_access(&s(e, "lab-result-1"), &w.cardio));
    assert!(!w.c.can_access(&s(e, "lab-result-1"), &w.gp));

    // Patient chooses to share the result with the GP as well.
    w.c.grant_access(&w.patient, &s(e, "lab-result-1"), &w.gp);
    assert!(w.c.can_access(&s(e, "lab-result-1"), &w.gp));

    // 5. Cardiologist completes and prescribes.
    w.c.complete_consultation(&w.cardio, &sp_visit);
    assert_eq!(w.balance(&w.cardio), CARDIO_FEE);
    let rx =
        w.c.issue_prescription(&w.cardio, &sp_visit, &s(e, "rx-1"), &h(e, 4), &30);

    // 6. Patient picks a pharmacy, which quotes; patient pays; pharmacy dispenses once.
    w.c.assign_pharmacy(&w.patient, &rx, &w.pharm);
    assert!(w.c.can_access(&s(e, "rx-1"), &w.pharm));
    w.c.quote_prescription(&w.pharm, &rx, &w.token.address, &150);
    w.c.pay_prescription(&w.patient, &rx);
    assert_eq!(w.escrow(), 150);
    w.c.dispense_prescription(&w.pharm, &rx);
    assert_eq!(
        w.c.get_prescription(&rx).unwrap().status,
        RxStatus::Dispensed
    );
    assert_eq!(w.balance(&w.pharm), 150);
    assert_eq!(w.escrow(), 0);

    // Totals: the patient paid exactly the sum of all fees.
    assert_eq!(
        w.balance(&w.patient),
        PATIENT_FUNDS - GP_FEE - CARDIO_FEE - LAB_FEE - 150
    );

    // Dashboards see the right history.
    assert_eq!(w.c.consultations_for(&w.patient, &0, &10).len(), 2);
    assert_eq!(
        w.c.consultations_for(&w.patient, &0, &10)
            .get(0)
            .unwrap()
            .status,
        ConsultStatus::Completed
    );
    assert_eq!(w.c.referrals_for(&w.cardio, &0, &10).len(), 1);
    assert_eq!(w.c.lab_orders_for(&w.lab, &0, &10).len(), 1);
    assert_eq!(w.c.prescriptions_for(&w.pharm, &0, &10).len(), 1);
    // ref-1, lab-order-1, lab-result-1, rx-1
    assert_eq!(w.c.records_for(&w.patient, &0, &10).len(), 4);
}
