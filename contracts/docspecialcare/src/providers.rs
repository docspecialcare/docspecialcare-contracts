use soroban_sdk::{contractimpl, Address, BytesN, Env, String, Vec};

use crate::errors::CareError;
use crate::events::ProviderRegistered;
use crate::storage::{self, DataKey, MAX_PAGE};
use crate::types::{Provider, Role};
use crate::{DocSpecialCare, DocSpecialCareArgs, DocSpecialCareClient};

const MAX_FIELD: u32 = 100;

pub(crate) fn load(env: &Env, account: &Address) -> Result<Provider, CareError> {
    storage::get(env, &DataKey::Provider(account.clone())).ok_or(CareError::ProviderNotFound)
}

/// Loads a provider and checks it is verified and has `role`.
pub(crate) fn load_verified(
    env: &Env,
    account: &Address,
    role: Role,
) -> Result<Provider, CareError> {
    let p = load(env, account)?;
    if p.role != role {
        return Err(CareError::WrongRole);
    }
    if !p.verified {
        return Err(CareError::ProviderNotVerified);
    }
    Ok(p)
}

#[contractimpl]
impl DocSpecialCare {
    /// A provider registers or updates their listing. Changing role clears
    /// verification unless auto-verify is on.
    pub fn register_provider(
        env: Env,
        provider: Address,
        role: Role,
        name: String,
        specialty: String,
        license_id: String,
        fee_token: Address,
        fee: i128,
    ) -> Result<(), CareError> {
        provider.require_auth();
        if name.is_empty()
            || name.len() > MAX_FIELD
            || specialty.len() > MAX_FIELD
            || license_id.len() > MAX_FIELD
            || fee < 0
        {
            return Err(CareError::InvalidInput);
        }
        storage::require_token(&env, &fee_token)?;

        let key = DataKey::Provider(provider.clone());
        let existing: Option<Provider> = storage::get(&env, &key);
        let now = env.ledger().timestamp();
        let verified = storage::auto_verify(&env)
            || existing
                .as_ref()
                .is_some_and(|p| p.verified && p.role == role);
        let registered_at = match &existing {
            Some(p) => p.registered_at,
            None => {
                let n = storage::provider_count(&env);
                storage::set(&env, &DataKey::ProviderAt(n), &provider);
                storage::set_provider_count(&env, n + 1);
                now
            }
        };
        storage::set(
            &env,
            &key,
            &Provider {
                account: provider.clone(),
                role,
                name,
                specialty,
                license_id,
                fee_token,
                fee,
                verified,
                registered_at,
            },
        );
        storage::bump_instance(&env);
        ProviderRegistered {
            account: provider,
            role,
            verified,
        }
        .publish(&env);
        Ok(())
    }

    /// Any user publishes the public half of their browser-generated x25519
    /// key, so others can encrypt record keys for them.
    pub fn set_encryption_key(env: Env, account: Address, public_key: BytesN<32>) {
        account.require_auth();
        storage::set(&env, &DataKey::EncryptionKey(account), &public_key);
    }

    pub fn get_encryption_key(env: Env, account: Address) -> Option<BytesN<32>> {
        storage::get(&env, &DataKey::EncryptionKey(account))
    }

    pub fn get_provider(env: Env, account: Address) -> Option<Provider> {
        storage::get(&env, &DataKey::Provider(account))
    }

    pub fn provider_count(env: Env) -> u32 {
        storage::provider_count(&env)
    }

    /// Providers in registration order. `offset`/`limit` page over all
    /// registrations, so a filtered page can hold fewer than `limit` items.
    pub fn list_providers(
        env: Env,
        role: Option<Role>,
        verified_only: bool,
        offset: u32,
        limit: u32,
    ) -> Vec<Provider> {
        let total = storage::provider_count(&env);
        let end = offset.saturating_add(limit.min(MAX_PAGE)).min(total);
        let mut out = Vec::new(&env);
        for i in offset..end {
            let Some(acc) = storage::get::<Address>(&env, &DataKey::ProviderAt(i)) else {
                continue;
            };
            let Some(p) = storage::get::<Provider>(&env, &DataKey::Provider(acc)) else {
                continue;
            };
            if role.is_some_and(|r| r != p.role) || (verified_only && !p.verified) {
                continue;
            }
            out.push_back(p);
        }
        out
    }
}
