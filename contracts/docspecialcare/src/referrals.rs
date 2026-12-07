//! Physician -> specialist referrals. A referral is what lets a patient book a
//! specialist, and it gives the specialist access to the referral letter.

use soroban_sdk::{contractimpl, Address, BytesN, Env, String, Vec};

use crate::consultations;
use crate::errors::CareError;
use crate::events::ReferralCreated;
use crate::providers;
use crate::records;
use crate::storage::{self, DataKey, IndexKind};
use crate::types::{RecordKind, Referral, Role};
use crate::{DocSpecialCare, DocSpecialCareArgs, DocSpecialCareClient};

#[contractimpl]
impl DocSpecialCare {
    /// The consulting provider refers the patient to a verified specialist and
    /// registers the encrypted letter, readable by patient, referrer and specialist.
    pub fn refer_to_specialist(
        env: Env,
        provider: Address,
        consultation_id: u64,
        specialist: Address,
        letter_record_id: String,
        letter_hash: BytesN<32>,
    ) -> Result<u64, CareError> {
        provider.require_auth();
        let c = consultations::load_for_provider(&env, consultation_id, &provider)?;
        if specialist == provider {
            return Err(CareError::SelfDealing);
        }
        providers::load_verified(&env, &specialist, Role::Specialist)?;
        records::insert(
            &env,
            &letter_record_id,
            &c.patient,
            RecordKind::ReferralLetter,
            &provider,
            &letter_hash,
            Some(consultation_id),
            Vec::from_array(
                &env,
                [c.patient.clone(), provider.clone(), specialist.clone()],
            ),
        )?;

        let id = storage::next_id(&env, IndexKind::Referral);
        storage::set(
            &env,
            &DataKey::Referral(id),
            &Referral {
                id,
                consultation_id,
                patient: c.patient.clone(),
                from_provider: provider.clone(),
                to_specialist: specialist.clone(),
                letter_record_id,
                created_at: env.ledger().timestamp(),
                used_by_consultation: None,
            },
        );
        for who in [&c.patient, &provider, &specialist] {
            storage::push_index(&env, IndexKind::Referral, who, id);
        }
        storage::bump_instance(&env);
        ReferralCreated {
            id,
            patient: c.patient,
            to_specialist: specialist,
        }
        .publish(&env);
        Ok(id)
    }

    pub fn get_referral(env: Env, id: u64) -> Option<Referral> {
        storage::get(&env, &DataKey::Referral(id))
    }

    /// Referrals where `account` is the patient, referrer or specialist, newest first.
    pub fn referrals_for(env: Env, account: Address, offset: u32, limit: u32) -> Vec<Referral> {
        let mut out = Vec::new(&env);
        for id in storage::read_index(&env, IndexKind::Referral, &account, offset, limit).iter() {
            if let Some(r) = storage::get::<Referral>(&env, &DataKey::Referral(id)) {
                out.push_back(r);
            }
        }
        out
    }
}
