//! Storage keys, TTL handling and the per-account indexes.
//!
//! Config and counters live in instance storage. Every entity and index entry
//! lives in its own persistent entry, so no single entry grows without bound.

use soroban_sdk::{contracttype, token, Address, Env, IntoVal, String, TryFromVal, Val, Vec};

use crate::errors::CareError;

/// ~5s ledgers.
pub const DAY_IN_LEDGERS: u32 = 17_280;
const INSTANCE_BUMP_THRESHOLD: u32 = 7 * DAY_IN_LEDGERS;
const INSTANCE_BUMP_TO: u32 = 30 * DAY_IN_LEDGERS;
const PERSISTENT_BUMP_THRESHOLD: u32 = 30 * DAY_IN_LEDGERS;
const PERSISTENT_BUMP_TO: u32 = 90 * DAY_IN_LEDGERS;

/// Largest page any list view returns.
pub const MAX_PAGE: u32 = 50;

/// Which per-account index an id belongs to.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum IndexKind {
    Consultation = 0,
    Referral = 1,
    LabOrder = 2,
    Prescription = 3,
}

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    // instance
    Admin,
    AutoVerify,
    TokenAllowed(Address),
    NextId(IndexKind),
    ProviderCount,
    // persistent
    Provider(Address),
    ProviderAt(u32),
    EncryptionKey(Address),
    Consultation(u64),
    Referral(u64),
    LabOrder(u64),
    Prescription(u64),
    Record(String),
    /// (provider, slot_start) -> consultation id while the slot is booked.
    Slot(Address, u64),
    IndexLen(IndexKind, Address),
    IndexAt(IndexKind, Address, u32),
    IndexHas(IndexKind, Address, u64),
    RecordIndexLen(Address),
    RecordIndexAt(Address, u32),
    RecordIndexHas(Address, String),
}

// ------------------------------------------------------------------ instance

pub fn bump_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_BUMP_THRESHOLD, INSTANCE_BUMP_TO);
}

pub fn admin(env: &Env) -> Address {
    env.storage().instance().get(&DataKey::Admin).unwrap()
}

pub fn set_admin(env: &Env, admin: &Address) {
    env.storage().instance().set(&DataKey::Admin, admin);
}

pub fn auto_verify(env: &Env) -> bool {
    env.storage()
        .instance()
        .get(&DataKey::AutoVerify)
        .unwrap_or(false)
}

pub fn set_auto_verify(env: &Env, on: bool) {
    env.storage().instance().set(&DataKey::AutoVerify, &on);
}

pub fn token_allowed(env: &Env, token: &Address) -> bool {
    env.storage()
        .instance()
        .get(&DataKey::TokenAllowed(token.clone()))
        .unwrap_or(false)
}

pub fn set_token_allowed(env: &Env, token: &Address, allowed: bool) {
    let key = DataKey::TokenAllowed(token.clone());
    if allowed {
        env.storage().instance().set(&key, &true);
    } else {
        env.storage().instance().remove(&key);
    }
}

pub fn require_token(env: &Env, token: &Address) -> Result<(), CareError> {
    if token_allowed(env, token) {
        Ok(())
    } else {
        Err(CareError::TokenNotAllowed)
    }
}

/// Ids start at 1 so 0 never names a real item.
pub fn next_id(env: &Env, kind: IndexKind) -> u64 {
    let key = DataKey::NextId(kind);
    let id: u64 = env.storage().instance().get(&key).unwrap_or(1);
    env.storage().instance().set(&key, &(id + 1));
    id
}

pub fn provider_count(env: &Env) -> u32 {
    env.storage()
        .instance()
        .get(&DataKey::ProviderCount)
        .unwrap_or(0)
}

pub fn set_provider_count(env: &Env, n: u32) {
    env.storage().instance().set(&DataKey::ProviderCount, &n);
}

// ---------------------------------------------------------------- persistent

pub fn get<V: TryFromVal<Env, Val>>(env: &Env, key: &DataKey) -> Option<V> {
    env.storage().persistent().get(key)
}

pub fn has(env: &Env, key: &DataKey) -> bool {
    env.storage().persistent().has(key)
}

pub fn set<V: IntoVal<Env, Val>>(env: &Env, key: &DataKey, value: &V) {
    let p = env.storage().persistent();
    p.set(key, value);
    p.extend_ttl(key, PERSISTENT_BUMP_THRESHOLD, PERSISTENT_BUMP_TO);
}

pub fn remove(env: &Env, key: &DataKey) {
    env.storage().persistent().remove(key);
}

// ------------------------------------------------------------------- indexes

/// Appends `id` to `account`'s index of `kind`, once.
pub fn push_index(env: &Env, kind: IndexKind, account: &Address, id: u64) {
    let has_key = DataKey::IndexHas(kind, account.clone(), id);
    if has(env, &has_key) {
        return;
    }
    let len_key = DataKey::IndexLen(kind, account.clone());
    let len: u32 = get(env, &len_key).unwrap_or(0);
    set(env, &DataKey::IndexAt(kind, account.clone(), len), &id);
    set(env, &len_key, &(len + 1));
    set(env, &has_key, &true);
}

pub fn index_len(env: &Env, kind: IndexKind, account: &Address) -> u32 {
    get(env, &DataKey::IndexLen(kind, account.clone())).unwrap_or(0)
}

/// Ids in `account`'s index, newest first, skipping `offset` and returning at most `limit`.
pub fn read_index(
    env: &Env,
    kind: IndexKind,
    account: &Address,
    offset: u32,
    limit: u32,
) -> Vec<u64> {
    let len = index_len(env, kind, account);
    let mut out = Vec::new(env);
    let limit = limit.min(MAX_PAGE);
    let mut i = len.saturating_sub(offset);
    while i > 0 && out.len() < limit {
        i -= 1;
        if let Some(id) = get::<u64>(env, &DataKey::IndexAt(kind, account.clone(), i)) {
            out.push_back(id);
        }
    }
    out
}

pub fn push_record_index(env: &Env, account: &Address, record_id: &String) {
    let has_key = DataKey::RecordIndexHas(account.clone(), record_id.clone());
    if has(env, &has_key) {
        return;
    }
    let len_key = DataKey::RecordIndexLen(account.clone());
    let len: u32 = get(env, &len_key).unwrap_or(0);
    set(
        env,
        &DataKey::RecordIndexAt(account.clone(), len),
        record_id,
    );
    set(env, &len_key, &(len + 1));
    set(env, &has_key, &true);
}

pub fn record_index_len(env: &Env, account: &Address) -> u32 {
    get(env, &DataKey::RecordIndexLen(account.clone())).unwrap_or(0)
}

pub fn read_record_index(env: &Env, account: &Address, offset: u32, limit: u32) -> Vec<String> {
    let len = record_index_len(env, account);
    let mut out = Vec::new(env);
    let limit = limit.min(MAX_PAGE);
    let mut i = len.saturating_sub(offset);
    while i > 0 && out.len() < limit {
        i -= 1;
        if let Some(id) = get::<String>(env, &DataKey::RecordIndexAt(account.clone(), i)) {
            out.push_back(id);
        }
    }
    out
}

// --------------------------------------------------------------------- funds

/// Moves `amount` of `token` from `from` into this contract's escrow.
pub fn escrow_in(env: &Env, token: &Address, from: &Address, amount: i128) {
    if amount > 0 {
        token::TokenClient::new(env, token).transfer(from, env.current_contract_address(), &amount);
    }
}

/// Pays `amount` of `token` out of escrow to `to`.
pub fn escrow_out(env: &Env, token: &Address, to: &Address, amount: i128) {
    if amount > 0 {
        token::TokenClient::new(env, token).transfer(&env.current_contract_address(), to, &amount);
    }
}
