//! DocSpecialCare care-pathway contract.
//!
//! One patient journey, enforced on-chain:
//!
//! ```text
//! book physician (fee escrowed) -> physician completes (fee released)
//!   -> physician refers to specialist -> patient books specialist with the referral
//!   -> specialist orders a lab test -> patient pays the lab (escrowed)
//!   -> lab submits the result hash (fee released, access granted)
//!   -> specialist issues a prescription -> patient picks a pharmacy
//!   -> pharmacy quotes -> patient pays (escrowed) -> pharmacy dispenses once (released)
//! ```
//!
//! Privacy rule: no plaintext medical data is stored here. Clinical content
//! (notes, referral letters, lab results, prescription details) lives off-chain,
//! encrypted in the browser. The contract stores content hashes and the access
//! list saying who may receive a decryption key.
//!
//! Payments use Stellar Asset Contract tokens (native XLM, USDC, ...) from an
//! admin-managed allow list. Every state-changing function takes the acting
//! account as its first argument and calls `require_auth` on it.
#![no_std]
// Contract entry points mirror the on-chain call, so some take many arguments.
#![allow(clippy::too_many_arguments)]

mod consultations;
mod errors;
mod events;
mod labs;
mod prescriptions;
mod providers;
mod records;
mod referrals;
mod storage;
mod types;

#[cfg(test)]
mod test;

pub use errors::CareError;
pub use types::*;

use soroban_sdk::{contract, contractimpl, Address, BytesN, ContractExecutable, Env, Vec};

use events::ProviderVerified;
use storage::DataKey;

/// Bumped when the contract's interface or storage layout changes.
pub const CONTRACT_VERSION: u32 = 1;

#[contract]
pub struct DocSpecialCare;

#[contractimpl]
impl DocSpecialCare {
    /// `tokens` is the initial allow list of payment tokens (e.g. the XLM and USDC asset contracts).
    /// With `auto_verify` on, providers are verified as soon as they register (for testnet demos).
    pub fn __constructor(env: Env, admin: Address, auto_verify: bool, tokens: Vec<Address>) {
        storage::set_admin(&env, &admin);
        storage::set_auto_verify(&env, auto_verify);
        for t in tokens.iter() {
            storage::set_token_allowed(&env, &t, true);
        }
        storage::bump_instance(&env);
    }

    pub fn version(_env: Env) -> u32 {
        CONTRACT_VERSION
    }

    pub fn admin(env: Env) -> Address {
        storage::admin(&env)
    }

    /// Hands the admin role to `new_admin`. Both accounts must sign.
    pub fn set_admin(env: Env, new_admin: Address) {
        storage::admin(&env).require_auth();
        new_admin.require_auth();
        storage::set_admin(&env, &new_admin);
        storage::bump_instance(&env);
    }

    pub fn set_auto_verify(env: Env, auto_verify: bool) {
        storage::admin(&env).require_auth();
        storage::set_auto_verify(&env, auto_verify);
        storage::bump_instance(&env);
    }

    pub fn auto_verify(env: Env) -> bool {
        storage::auto_verify(&env)
    }

    /// Adds or removes a payment token. Removing a token blocks new bookings,
    /// orders and quotes in it; items already escrowed in it still settle.
    pub fn set_token_allowed(env: Env, token: Address, allowed: bool) {
        storage::admin(&env).require_auth();
        storage::set_token_allowed(&env, &token, allowed);
        storage::bump_instance(&env);
    }

    pub fn is_token_allowed(env: Env, token: Address) -> bool {
        storage::token_allowed(&env, &token)
    }

    /// Admin marks a provider's licence as checked (or revokes that).
    pub fn verify_provider(env: Env, account: Address, verified: bool) -> Result<(), CareError> {
        storage::admin(&env).require_auth();
        let key = DataKey::Provider(account.clone());
        let mut p: Provider = storage::get(&env, &key).ok_or(CareError::ProviderNotFound)?;
        p.verified = verified;
        storage::set(&env, &key, &p);
        storage::bump_instance(&env);
        ProviderVerified { account, verified }.publish(&env);
        Ok(())
    }

    /// Replaces the contract code. Storage is kept.
    pub fn upgrade(env: Env, new_wasm_hash: BytesN<32>) {
        storage::admin(&env).require_auth();
        env.deployer()
            .update_current_contract(ContractExecutable::Wasm(new_wasm_hash));
    }
}
