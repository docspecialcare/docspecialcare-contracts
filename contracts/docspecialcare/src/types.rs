use soroban_sdk::{contracttype, Address, BytesN, String, Vec};

/// What a registered provider does. Only physicians and specialists take consultations.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Role {
    Physician = 0,
    Specialist = 1,
    Laboratory = 2,
    Pharmacy = 3,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Provider {
    pub account: Address,
    pub role: Role,
    pub name: String,
    /// Free text, e.g. "Cardiology" for a specialist or "Haematology" for a lab.
    pub specialty: String,
    pub license_id: String,
    /// Token (Stellar Asset Contract) the fee is charged in, e.g. native XLM or USDC.
    pub fee_token: Address,
    /// Consultation fee (physician/specialist) or test fee (laboratory), in the token's base units.
    pub fee: i128,
    pub verified: bool,
    pub registered_at: u64,
}

#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum ConsultStatus {
    Booked = 0,
    Completed = 1,
    Cancelled = 2,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Consultation {
    pub id: u64,
    pub patient: Address,
    pub provider: Address,
    pub provider_role: Role,
    pub token: Address,
    /// Amount held in escrow by this contract until the consultation is completed or cancelled.
    pub fee: i128,
    /// Slot start, unix seconds.
    pub slot_start: u64,
    pub referral_id: Option<u64>,
    pub status: ConsultStatus,
    pub created_at: u64,
    pub closed_at: Option<u64>,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Referral {
    pub id: u64,
    pub consultation_id: u64,
    pub patient: Address,
    pub from_provider: Address,
    pub to_specialist: Address,
    /// Off-chain id of the encrypted referral letter.
    pub letter_record_id: String,
    pub created_at: u64,
    /// Set while a booking made with this referral is open or completed.
    pub used_by_consultation: Option<u64>,
}

#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum LabStatus {
    AwaitingPayment = 0,
    Paid = 1,
    ResultReady = 2,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LabOrder {
    pub id: u64,
    pub consultation_id: u64,
    pub patient: Address,
    pub ordered_by: Address,
    pub lab: Address,
    pub token: Address,
    pub fee: i128,
    /// Off-chain id of the encrypted order (which tests were requested).
    pub order_record_id: String,
    pub status: LabStatus,
    /// Off-chain id of the encrypted result, once submitted.
    pub result_record_id: Option<String>,
    pub created_at: u64,
    pub completed_at: Option<u64>,
}

#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum RxStatus {
    Issued = 0,
    Quoted = 1,
    Paid = 2,
    Dispensed = 3,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Prescription {
    pub id: u64,
    pub consultation_id: u64,
    pub patient: Address,
    pub prescriber: Address,
    /// Off-chain id of the encrypted prescription details.
    pub record_id: String,
    /// sha-256 of the encrypted prescription; lets a pharmacy check it was not altered.
    pub details_hash: BytesN<32>,
    pub issued_at: u64,
    pub expires_at: u64,
    pub pharmacy: Option<Address>,
    pub token: Option<Address>,
    pub price: Option<i128>,
    pub status: RxStatus,
    pub dispensed_at: Option<u64>,
}

#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum RecordKind {
    ConsultNote = 0,
    ReferralLetter = 1,
    LabOrder = 2,
    LabResult = 3,
    Prescription = 4,
    PatientUpload = 5,
}

/// Pointer to an encrypted off-chain record, plus the list of accounts allowed
/// to receive its decryption key. The contract never sees the plaintext.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Record {
    pub id: String,
    pub patient: Address,
    pub kind: RecordKind,
    pub uploaded_by: Address,
    /// sha-256 of the ciphertext.
    pub content_hash: BytesN<32>,
    pub consultation_id: Option<u64>,
    pub viewers: Vec<Address>,
    pub created_at: u64,
}
