//! Unit tests. `setup()` deploys the contract with one payment token and one
//! verified provider of each role, and funds a patient.

extern crate std;

use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token::{StellarAssetClient, TokenClient},
    vec, Address, BytesN, Env, String,
};

use crate::{DocSpecialCare, DocSpecialCareClient, Role};

mod admin;
mod consultations;
mod journey;
mod labs;
mod prescriptions;
mod records;
mod referrals;

pub const NOW: u64 = 1_750_000_000;
pub const HOUR: u64 = 60 * 60;
pub const DAY: u64 = 24 * HOUR;
pub const SLOT: u64 = NOW + HOUR;

pub const GP_FEE: i128 = 100;
pub const CARDIO_FEE: i128 = 300;
pub const LAB_FEE: i128 = 200;
pub const PATIENT_FUNDS: i128 = 10_000;

pub struct World {
    pub env: Env,
    pub c: DocSpecialCareClient<'static>,
    pub token: TokenClient<'static>,
    pub token_admin: StellarAssetClient<'static>,
    pub admin: Address,
    pub gp: Address,
    pub cardio: Address,
    pub lab: Address,
    pub pharm: Address,
    pub patient: Address,
}

/// Asserts that a `try_` client call failed with the given contract error.
#[macro_export]
macro_rules! assert_care_err {
    ($call:expr, $err:expr) => {
        assert_eq!(
            $call
                .err()
                .expect("call should fail")
                .expect("contract error"),
            $err
        )
    };
}

pub fn s(env: &Env, v: &str) -> String {
    String::from_str(env, v)
}

/// A stand-in sha-256 of ciphertext.
pub fn h(env: &Env, n: u8) -> BytesN<32> {
    BytesN::from_array(env, &[n; 32])
}

impl World {
    pub fn balance(&self, who: &Address) -> i128 {
        self.token.balance(who)
    }

    pub fn escrow(&self) -> i128 {
        self.token.balance(&self.c.address)
    }

    pub fn set_time(&self, t: u64) {
        self.env.ledger().set_timestamp(t);
    }

    pub fn register(&self, who: &Address, role: Role, fee: i128) {
        self.c.register_provider(
            who,
            &role,
            &s(&self.env, "Provider"),
            &s(&self.env, "General"),
            &s(&self.env, "LIC-1"),
            &self.token.address,
            &fee,
        );
    }

    /// Patient books the GP at SLOT; returns the consultation id.
    pub fn book_gp(&self) -> u64 {
        self.c
            .book_consultation(&self.patient, &self.gp, &SLOT, &None)
    }

    /// GP visit followed by a referral to the cardiologist; returns (gp visit, referral).
    pub fn gp_visit_with_referral(&self) -> (u64, u64) {
        let visit = self.book_gp();
        let referral = self.c.refer_to_specialist(
            &self.gp,
            &visit,
            &self.cardio,
            &s(&self.env, "ref-1"),
            &h(&self.env, 1),
        );
        (visit, referral)
    }

    /// Full path up to an open specialist consultation; returns its id.
    pub fn specialist_visit(&self) -> u64 {
        let (_, referral) = self.gp_visit_with_referral();
        self.c
            .book_consultation(&self.patient, &self.cardio, &(SLOT + HOUR), &Some(referral))
    }
}

pub fn setup() -> World {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(NOW);

    let admin = Address::generate(&env);
    let sac = env.register_stellar_asset_contract_v2(admin.clone());
    let token = TokenClient::new(&env, &sac.address());
    let token_admin = StellarAssetClient::new(&env, &sac.address());

    let id = env.register(DocSpecialCare, (&admin, false, vec![&env, sac.address()]));
    let c = DocSpecialCareClient::new(&env, &id);

    let w = World {
        gp: Address::generate(&env),
        cardio: Address::generate(&env),
        lab: Address::generate(&env),
        pharm: Address::generate(&env),
        patient: Address::generate(&env),
        env,
        c,
        token,
        token_admin,
        admin,
    };
    for (who, role, fee) in [
        (&w.gp, Role::Physician, GP_FEE),
        (&w.cardio, Role::Specialist, CARDIO_FEE),
        (&w.lab, Role::Laboratory, LAB_FEE),
        (&w.pharm, Role::Pharmacy, 0),
    ] {
        w.register(who, role, fee);
        w.c.verify_provider(who, &true);
    }
    w.token_admin.mint(&w.patient, &PATIENT_FUNDS);
    w
}
