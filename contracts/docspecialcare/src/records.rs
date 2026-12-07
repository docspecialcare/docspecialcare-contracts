//! Record access list. A record is a pointer to an encrypted off-chain blob:
//! its id, its ciphertext hash and the accounts that may receive its key.
//! The patient always keeps access and is the only one who can grant or revoke it.

use soroban_sdk::{contractimpl, Address, BytesN, Env, String, Vec};

use crate::consultations;
use crate::errors::CareError;
use crate::events::{AccessGranted, AccessRevoked, RecordAdded};
use crate::storage::{self, DataKey};
use crate::types::{Record, RecordKind};
use crate::{DocSpecialCare, DocSpecialCareArgs, DocSpecialCareClient};

pub const MAX_RECORD_ID: u32 = 64;
pub const MAX_VIEWERS: u32 = 20;

pub(crate) fn load(env: &Env, record_id: &String) -> Result<Record, CareError> {
    storage::get(env, &DataKey::Record(record_id.clone())).ok_or(CareError::RecordNotFound)
}

/// Stores a new record; `viewers` may repeat accounts, duplicates are dropped.
pub(crate) fn insert(
    env: &Env,
    record_id: &String,
    patient: &Address,
    kind: RecordKind,
    uploaded_by: &Address,
    content_hash: &BytesN<32>,
    consultation_id: Option<u64>,
    viewers: Vec<Address>,
) -> Result<(), CareError> {
    if record_id.is_empty() || record_id.len() > MAX_RECORD_ID {
        return Err(CareError::InvalidInput);
    }
    let key = DataKey::Record(record_id.clone());
    if storage::has(env, &key) {
        return Err(CareError::RecordExists);
    }
    let mut uniq: Vec<Address> = Vec::new(env);
    for v in viewers.iter() {
        if !uniq.contains(&v) {
            uniq.push_back(v);
        }
    }
    for v in uniq.iter() {
        storage::push_record_index(env, &v, record_id);
    }
    storage::set(
        env,
        &key,
        &Record {
            id: record_id.clone(),
            patient: patient.clone(),
            kind,
            uploaded_by: uploaded_by.clone(),
            content_hash: content_hash.clone(),
            consultation_id,
            viewers: uniq,
            created_at: env.ledger().timestamp(),
        },
    );
    RecordAdded {
        patient: patient.clone(),
        record_id: record_id.clone(),
        kind,
    }
    .publish(env);
    Ok(())
}

pub(crate) fn add_viewer(
    env: &Env,
    record_id: &String,
    account: &Address,
) -> Result<(), CareError> {
    let mut r = load(env, record_id)?;
    if r.viewers.contains(account) {
        return Ok(());
    }
    if r.viewers.len() >= MAX_VIEWERS {
        return Err(CareError::TooManyViewers);
    }
    r.viewers.push_back(account.clone());
    storage::set(env, &DataKey::Record(record_id.clone()), &r);
    storage::push_record_index(env, account, record_id);
    Ok(())
}

pub(crate) fn remove_viewer(
    env: &Env,
    record_id: &String,
    account: &Address,
) -> Result<(), CareError> {
    let mut r = load(env, record_id)?;
    if let Some(i) = r.viewers.first_index_of(account) {
        r.viewers.remove(i);
        storage::set(env, &DataKey::Record(record_id.clone()), &r);
    }
    Ok(())
}

#[contractimpl]
impl DocSpecialCare {
    /// A patient uploads their own record (`PatientUpload`), or a provider
    /// attaches a `ConsultNote` to a consultation they ran with that patient.
    /// Other kinds are created by the referral, lab and prescription functions.
    pub fn add_record(
        env: Env,
        caller: Address,
        record_id: String,
        patient: Address,
        kind: RecordKind,
        content_hash: BytesN<32>,
        consultation_id: Option<u64>,
    ) -> Result<(), CareError> {
        caller.require_auth();
        let mut viewers = Vec::from_array(&env, [patient.clone()]);
        match kind {
            RecordKind::PatientUpload => {
                if caller != patient {
                    return Err(CareError::NotParticipant);
                }
            }
            RecordKind::ConsultNote => {
                let cid = consultation_id.ok_or(CareError::InvalidInput)?;
                let c = consultations::load(&env, cid)?;
                if c.provider != caller || c.patient != patient {
                    return Err(CareError::NotParticipant);
                }
                viewers.push_back(caller.clone());
            }
            _ => return Err(CareError::WrongRecordKind),
        }
        insert(
            &env,
            &record_id,
            &patient,
            kind,
            &caller,
            &content_hash,
            consultation_id,
            viewers,
        )
    }

    /// Patient shares a record, e.g. a lab result with their GP.
    pub fn grant_access(
        env: Env,
        patient: Address,
        record_id: String,
        account: Address,
    ) -> Result<(), CareError> {
        patient.require_auth();
        let r = load(&env, &record_id)?;
        if r.patient != patient {
            return Err(CareError::NotParticipant);
        }
        add_viewer(&env, &record_id, &account)?;
        AccessGranted { account, record_id }.publish(&env);
        Ok(())
    }

    /// Patient withdraws someone's access. Clients must also stop serving the
    /// wrapped key; anything already decrypted cannot be taken back.
    pub fn revoke_access(
        env: Env,
        patient: Address,
        record_id: String,
        account: Address,
    ) -> Result<(), CareError> {
        patient.require_auth();
        let r = load(&env, &record_id)?;
        if r.patient != patient {
            return Err(CareError::NotParticipant);
        }
        if account == patient {
            return Err(CareError::CannotRevokePatient);
        }
        remove_viewer(&env, &record_id, &account)?;
        AccessRevoked { account, record_id }.publish(&env);
        Ok(())
    }

    pub fn get_record(env: Env, record_id: String) -> Option<Record> {
        storage::get(&env, &DataKey::Record(record_id))
    }

    pub fn can_access(env: Env, record_id: String, account: Address) -> bool {
        load(&env, &record_id).is_ok_and(|r| r.viewers.contains(&account))
    }

    /// Number of entries in `account`'s record index (records it was ever
    /// given), i.e. the end for paging through `records_for`.
    pub fn record_index_len(env: Env, account: Address) -> u32 {
        storage::record_index_len(&env, &account)
    }

    /// Records `account` can currently view, newest first. Paging is over every
    /// record the account was ever given, so a page can hold fewer than `limit`.
    pub fn records_for(env: Env, account: Address, offset: u32, limit: u32) -> Vec<Record> {
        let mut out = Vec::new(&env);
        for id in storage::read_record_index(&env, &account, offset, limit).iter() {
            if let Ok(r) = load(&env, &id) {
                if r.viewers.contains(&account) {
                    out.push_back(r);
                }
            }
        }
        out
    }
}
