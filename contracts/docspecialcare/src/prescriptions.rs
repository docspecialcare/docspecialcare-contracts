//! Prescriptions. Issued by the consulting provider, sent by the patient to a
//! pharmacy of their choice, paid into escrow and dispensed exactly once.

use soroban_sdk::{contractimpl, Address, BytesN, Env, String, Vec};

use crate::consultations;
use crate::errors::CareError;
use crate::events::{
    PharmacyAssigned, PrescriptionDispensed, PrescriptionIssued, PrescriptionPaid,
    PrescriptionQuoted,
};
use crate::providers;
use crate::records;
use crate::storage::{self, DataKey, IndexKind};
use crate::types::{Prescription, RecordKind, Role, RxStatus};
use crate::{DocSpecialCare, DocSpecialCareArgs, DocSpecialCareClient};

const DAY_SECS: u64 = 24 * 60 * 60;
pub const MAX_VALID_DAYS: u32 = 365;

fn load(env: &Env, id: u64) -> Result<Prescription, CareError> {
    storage::get(env, &DataKey::Prescription(id)).ok_or(CareError::PrescriptionNotFound)
}

fn save(env: &Env, rx: &Prescription) {
    storage::set(env, &DataKey::Prescription(rx.id), rx);
}

fn is_assigned_pharmacy(rx: &Prescription, who: &Address) -> bool {
    rx.pharmacy.as_ref() == Some(who)
}

#[contractimpl]
impl DocSpecialCare {
    /// The consulting provider issues a prescription valid for `valid_days`.
    /// The encrypted details are readable by patient and prescriber until a
    /// pharmacy is assigned.
    pub fn issue_prescription(
        env: Env,
        prescriber: Address,
        consultation_id: u64,
        record_id: String,
        details_hash: BytesN<32>,
        valid_days: u32,
    ) -> Result<u64, CareError> {
        prescriber.require_auth();
        let c = consultations::load_for_provider(&env, consultation_id, &prescriber)?;
        if valid_days == 0 || valid_days > MAX_VALID_DAYS {
            return Err(CareError::InvalidInput);
        }
        records::insert(
            &env,
            &record_id,
            &c.patient,
            RecordKind::Prescription,
            &prescriber,
            &details_hash,
            Some(consultation_id),
            Vec::from_array(&env, [c.patient.clone(), prescriber.clone()]),
        )?;
        let now = env.ledger().timestamp();
        let expires_at = now + valid_days as u64 * DAY_SECS;
        let id = storage::next_id(&env, IndexKind::Prescription);
        save(
            &env,
            &Prescription {
                id,
                consultation_id,
                patient: c.patient.clone(),
                prescriber: prescriber.clone(),
                record_id,
                details_hash,
                issued_at: now,
                expires_at,
                pharmacy: None,
                token: None,
                price: None,
                status: RxStatus::Issued,
                dispensed_at: None,
            },
        );
        storage::push_index(&env, IndexKind::Prescription, &c.patient, id);
        storage::push_index(&env, IndexKind::Prescription, &prescriber, id);
        storage::bump_instance(&env);
        PrescriptionIssued {
            id,
            patient: c.patient,
            expires_at,
        }
        .publish(&env);
        Ok(id)
    }

    /// Patient picks (or changes) the pharmacy. The new pharmacy gains access
    /// to the prescription record and any previous one loses it; an open quote is cleared.
    pub fn assign_pharmacy(
        env: Env,
        patient: Address,
        prescription_id: u64,
        pharmacy: Address,
    ) -> Result<(), CareError> {
        patient.require_auth();
        let mut rx = load(&env, prescription_id)?;
        if rx.patient != patient {
            return Err(CareError::NotParticipant);
        }
        if !matches!(rx.status, RxStatus::Issued | RxStatus::Quoted) {
            return Err(CareError::InvalidStatus);
        }
        if env.ledger().timestamp() >= rx.expires_at {
            return Err(CareError::PrescriptionExpired);
        }
        providers::load_verified(&env, &pharmacy, Role::Pharmacy)?;
        if let Some(old) = rx.pharmacy.replace(pharmacy.clone()) {
            if old != pharmacy && old != rx.patient {
                records::remove_viewer(&env, &rx.record_id, &old)?;
            }
        }
        rx.status = RxStatus::Issued;
        rx.token = None;
        rx.price = None;
        records::add_viewer(&env, &rx.record_id, &pharmacy)?;
        save(&env, &rx);
        storage::push_index(&env, IndexKind::Prescription, &pharmacy, prescription_id);
        PharmacyAssigned {
            id: prescription_id,
            pharmacy,
        }
        .publish(&env);
        Ok(())
    }

    /// The assigned pharmacy sets (or updates) its price.
    pub fn quote_prescription(
        env: Env,
        pharmacy: Address,
        prescription_id: u64,
        token: Address,
        price: i128,
    ) -> Result<(), CareError> {
        pharmacy.require_auth();
        let mut rx = load(&env, prescription_id)?;
        if !is_assigned_pharmacy(&rx, &pharmacy) {
            return Err(CareError::NotParticipant);
        }
        if !matches!(rx.status, RxStatus::Issued | RxStatus::Quoted) {
            return Err(CareError::InvalidStatus);
        }
        if price < 0 {
            return Err(CareError::InvalidInput);
        }
        storage::require_token(&env, &token)?;
        rx.token = Some(token.clone());
        rx.price = Some(price);
        rx.status = RxStatus::Quoted;
        save(&env, &rx);
        PrescriptionQuoted {
            id: prescription_id,
            token,
            price,
        }
        .publish(&env);
        Ok(())
    }

    /// Patient accepts the open quote and pays it into escrow.
    pub fn pay_prescription(
        env: Env,
        patient: Address,
        prescription_id: u64,
    ) -> Result<(), CareError> {
        patient.require_auth();
        let mut rx = load(&env, prescription_id)?;
        if rx.patient != patient {
            return Err(CareError::NotParticipant);
        }
        if rx.status != RxStatus::Quoted {
            return Err(CareError::InvalidStatus);
        }
        if env.ledger().timestamp() >= rx.expires_at {
            return Err(CareError::PrescriptionExpired);
        }
        let (token, price) = (rx.token.clone().unwrap(), rx.price.unwrap());
        storage::escrow_in(&env, &token, &patient, price);
        rx.status = RxStatus::Paid;
        save(&env, &rx);
        PrescriptionPaid {
            id: prescription_id,
            amount: price,
        }
        .publish(&env);
        Ok(())
    }

    /// The assigned pharmacy hands over the medication. This can happen once;
    /// the escrowed payment is released to the pharmacy.
    pub fn dispense_prescription(
        env: Env,
        pharmacy: Address,
        prescription_id: u64,
    ) -> Result<(), CareError> {
        pharmacy.require_auth();
        let mut rx = load(&env, prescription_id)?;
        if !is_assigned_pharmacy(&rx, &pharmacy) {
            return Err(CareError::NotParticipant);
        }
        match rx.status {
            RxStatus::Dispensed => return Err(CareError::AlreadyDispensed),
            RxStatus::Paid => {}
            _ => return Err(CareError::InvalidStatus),
        }
        rx.status = RxStatus::Dispensed;
        rx.dispensed_at = Some(env.ledger().timestamp());
        save(&env, &rx);
        storage::escrow_out(
            &env,
            &rx.token.clone().unwrap(),
            &pharmacy,
            rx.price.unwrap(),
        );
        PrescriptionDispensed {
            id: prescription_id,
            pharmacy,
        }
        .publish(&env);
        Ok(())
    }

    pub fn get_prescription(env: Env, id: u64) -> Option<Prescription> {
        storage::get(&env, &DataKey::Prescription(id))
    }

    /// Prescriptions where `account` is patient, prescriber or a pharmacy it was
    /// ever assigned to, newest first.
    pub fn prescriptions_for(
        env: Env,
        account: Address,
        offset: u32,
        limit: u32,
    ) -> Vec<Prescription> {
        let mut out = Vec::new(&env);
        for id in storage::read_index(&env, IndexKind::Prescription, &account, offset, limit).iter()
        {
            if let Ok(rx) = load(&env, id) {
                out.push_back(rx);
            }
        }
        out
    }
}
