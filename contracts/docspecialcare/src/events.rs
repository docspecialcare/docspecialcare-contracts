//! Events published by the contract. Indexers and the web app subscribe to these
//! instead of polling. None of them carry medical content.

use soroban_sdk::{contractevent, Address, String};

use crate::types::{RecordKind, Role};

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProviderRegistered {
    #[topic]
    pub account: Address,
    pub role: Role,
    pub verified: bool,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProviderVerified {
    #[topic]
    pub account: Address,
    pub verified: bool,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConsultationBooked {
    #[topic]
    pub id: u64,
    pub patient: Address,
    pub provider: Address,
    pub token: Address,
    pub fee: i128,
    pub slot_start: u64,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConsultationCompleted {
    #[topic]
    pub id: u64,
    pub paid: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConsultationCancelled {
    #[topic]
    pub id: u64,
    pub refunded: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReferralCreated {
    #[topic]
    pub id: u64,
    pub patient: Address,
    pub to_specialist: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LabOrdered {
    #[topic]
    pub id: u64,
    pub patient: Address,
    pub lab: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LabPaid {
    #[topic]
    pub id: u64,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LabResultSubmitted {
    #[topic]
    pub id: u64,
    pub record_id: String,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PrescriptionIssued {
    #[topic]
    pub id: u64,
    pub patient: Address,
    pub expires_at: u64,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PharmacyAssigned {
    #[topic]
    pub id: u64,
    pub pharmacy: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PrescriptionQuoted {
    #[topic]
    pub id: u64,
    pub token: Address,
    pub price: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PrescriptionPaid {
    #[topic]
    pub id: u64,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PrescriptionDispensed {
    #[topic]
    pub id: u64,
    pub pharmacy: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecordAdded {
    #[topic]
    pub patient: Address,
    pub record_id: String,
    pub kind: RecordKind,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccessGranted {
    #[topic]
    pub account: Address,
    pub record_id: String,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccessRevoked {
    #[topic]
    pub account: Address,
    pub record_id: String,
}
