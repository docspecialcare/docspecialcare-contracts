//! Consult-fee escrow. The patient's fee moves into the contract at booking
//! and leaves exactly once: to the provider on completion, or back to the
//! patient on cancellation.

use soroban_sdk::{contractimpl, Address, Env, Vec};

use crate::errors::CareError;
use crate::events::{ConsultationBooked, ConsultationCancelled, ConsultationCompleted};
use crate::providers;
use crate::storage::{self, DataKey, IndexKind};
use crate::types::{ConsultStatus, Consultation, Referral, Role};
use crate::{DocSpecialCare, DocSpecialCareArgs, DocSpecialCareClient};

/// After a slot starts, the patient may reclaim an uncompleted fee once this
/// many seconds have passed (provider no-show protection).
pub const NO_SHOW_GRACE_SECS: u64 = 24 * 60 * 60;

/// Upper bound on how many of a provider's consultations `booked_slots` scans.
const SLOT_SCAN: u32 = 50;

pub(crate) fn load(env: &Env, id: u64) -> Result<Consultation, CareError> {
    storage::get(env, &DataKey::Consultation(id)).ok_or(CareError::ConsultationNotFound)
}

/// Loads a consultation that `provider` ran and that was not cancelled; used
/// before referring, ordering tests or prescribing.
pub(crate) fn load_for_provider(
    env: &Env,
    id: u64,
    provider: &Address,
) -> Result<Consultation, CareError> {
    let c = load(env, id)?;
    if &c.provider != provider {
        return Err(CareError::NotParticipant);
    }
    if c.status == ConsultStatus::Cancelled {
        return Err(CareError::InvalidStatus);
    }
    Ok(c)
}

#[contractimpl]
impl DocSpecialCare {
    /// Patient books a slot and pays the fee into escrow. A specialist can
    /// only be booked with an unused referral to them for this patient.
    pub fn book_consultation(
        env: Env,
        patient: Address,
        provider: Address,
        slot_start: u64,
        referral_id: Option<u64>,
    ) -> Result<u64, CareError> {
        patient.require_auth();
        let p = providers::load(&env, &provider)?;
        if !matches!(p.role, Role::Physician | Role::Specialist) {
            return Err(CareError::WrongRole);
        }
        if !p.verified {
            return Err(CareError::ProviderNotVerified);
        }
        if patient == provider {
            return Err(CareError::SelfDealing);
        }
        if slot_start <= env.ledger().timestamp() {
            return Err(CareError::SlotInPast);
        }
        let slot_key = DataKey::Slot(provider.clone(), slot_start);
        if storage::has(&env, &slot_key) {
            return Err(CareError::SlotTaken);
        }
        storage::require_token(&env, &p.fee_token)?;

        let id = storage::next_id(&env, IndexKind::Consultation);
        let referral_id = if p.role == Role::Specialist {
            let rid = referral_id.ok_or(CareError::ReferralRequired)?;
            let rkey = DataKey::Referral(rid);
            let mut r: Referral = storage::get(&env, &rkey).ok_or(CareError::ReferralNotFound)?;
            if r.patient != patient || r.to_specialist != provider {
                return Err(CareError::ReferralMismatch);
            }
            if r.used_by_consultation.is_some() {
                return Err(CareError::ReferralUsed);
            }
            r.used_by_consultation = Some(id);
            storage::set(&env, &rkey, &r);
            Some(rid)
        } else {
            None
        };

        storage::escrow_in(&env, &p.fee_token, &patient, p.fee);

        let now = env.ledger().timestamp();
        storage::set(
            &env,
            &DataKey::Consultation(id),
            &Consultation {
                id,
                patient: patient.clone(),
                provider: provider.clone(),
                provider_role: p.role,
                token: p.fee_token.clone(),
                fee: p.fee,
                slot_start,
                referral_id,
                status: ConsultStatus::Booked,
                created_at: now,
                closed_at: None,
            },
        );
        storage::set(&env, &slot_key, &id);
        storage::push_index(&env, IndexKind::Consultation, &patient, id);
        storage::push_index(&env, IndexKind::Consultation, &provider, id);
        storage::bump_instance(&env);

        ConsultationBooked {
            id,
            patient,
            provider,
            token: p.fee_token,
            fee: p.fee,
            slot_start,
        }
        .publish(&env);
        Ok(id)
    }

    /// The provider marks the consultation done, once its slot has started;
    /// the escrowed fee is released to them.
    pub fn complete_consultation(
        env: Env,
        provider: Address,
        consultation_id: u64,
    ) -> Result<(), CareError> {
        provider.require_auth();
        let mut c = load(&env, consultation_id)?;
        if c.provider != provider {
            return Err(CareError::NotParticipant);
        }
        if c.status != ConsultStatus::Booked {
            return Err(CareError::InvalidStatus);
        }
        let now = env.ledger().timestamp();
        if now < c.slot_start {
            return Err(CareError::TooEarly);
        }
        c.status = ConsultStatus::Completed;
        c.closed_at = Some(now);
        storage::set(&env, &DataKey::Consultation(consultation_id), &c);
        storage::remove(&env, &DataKey::Slot(c.provider.clone(), c.slot_start));
        storage::escrow_out(&env, &c.token, &c.provider, c.fee);
        ConsultationCompleted {
            id: consultation_id,
            paid: c.fee,
        }
        .publish(&env);
        Ok(())
    }

    /// Refunds the patient in full. Allowed for the provider at any time, and
    /// for the patient before the slot starts or after the no-show grace period.
    /// A referral used for the booking becomes usable again.
    pub fn cancel_consultation(
        env: Env,
        caller: Address,
        consultation_id: u64,
    ) -> Result<(), CareError> {
        caller.require_auth();
        let mut c = load(&env, consultation_id)?;
        if c.status != ConsultStatus::Booked {
            return Err(CareError::InvalidStatus);
        }
        let now = env.ledger().timestamp();
        if caller == c.patient {
            let in_window = now >= c.slot_start && now < c.slot_start + NO_SHOW_GRACE_SECS;
            if in_window {
                return Err(CareError::CancelWindowClosed);
            }
        } else if caller != c.provider {
            return Err(CareError::NotParticipant);
        }
        c.status = ConsultStatus::Cancelled;
        c.closed_at = Some(now);
        storage::set(&env, &DataKey::Consultation(consultation_id), &c);
        storage::remove(&env, &DataKey::Slot(c.provider.clone(), c.slot_start));
        if let Some(rid) = c.referral_id {
            let rkey = DataKey::Referral(rid);
            if let Some(mut r) = storage::get::<Referral>(&env, &rkey) {
                r.used_by_consultation = None;
                storage::set(&env, &rkey, &r);
            }
        }
        storage::escrow_out(&env, &c.token, &c.patient, c.fee);
        ConsultationCancelled {
            id: consultation_id,
            refunded: c.fee,
        }
        .publish(&env);
        Ok(())
    }

    pub fn get_consultation(env: Env, id: u64) -> Option<Consultation> {
        storage::get(&env, &DataKey::Consultation(id))
    }

    pub fn is_slot_booked(env: Env, provider: Address, slot_start: u64) -> bool {
        storage::has(&env, &DataKey::Slot(provider, slot_start))
    }

    /// Start times of the provider's open bookings among their most recent consultations.
    pub fn booked_slots(env: Env, provider: Address) -> Vec<u64> {
        let mut out = Vec::new(&env);
        for id in storage::read_index(&env, IndexKind::Consultation, &provider, 0, SLOT_SCAN).iter()
        {
            if let Ok(c) = load(&env, id) {
                if c.provider == provider && c.status == ConsultStatus::Booked {
                    out.push_back(c.slot_start);
                }
            }
        }
        out
    }

    /// Consultations where `account` is patient or provider, newest first.
    pub fn consultations_for(
        env: Env,
        account: Address,
        offset: u32,
        limit: u32,
    ) -> Vec<Consultation> {
        let mut out = Vec::new(&env);
        for id in storage::read_index(&env, IndexKind::Consultation, &account, offset, limit).iter()
        {
            if let Ok(c) = load(&env, id) {
                out.push_back(c);
            }
        }
        out
    }
}
