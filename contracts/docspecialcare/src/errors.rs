use soroban_sdk::contracterror;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum CareError {
    /// A field is empty, too long, or a number is out of range.
    InvalidInput = 1,
    /// The fee or price token is not on the admin's allow list.
    TokenNotAllowed = 2,
    ProviderNotFound = 3,
    ProviderNotVerified = 4,
    /// The provider's role does not allow this action (e.g. booking a lab as a consultation).
    WrongRole = 5,
    /// Booking, referring or prescribing to yourself.
    SelfDealing = 6,
    SlotInPast = 7,
    SlotTaken = 8,
    ReferralRequired = 9,
    ReferralNotFound = 10,
    /// The referral is for a different patient or specialist.
    ReferralMismatch = 11,
    ReferralUsed = 12,
    ConsultationNotFound = 13,
    /// The caller is not the party allowed to perform this action.
    NotParticipant = 14,
    /// The item is not in a state that allows this action.
    InvalidStatus = 15,
    /// The patient cannot cancel between slot start and the end of the no-show grace period.
    CancelWindowClosed = 16,
    /// The provider cannot complete a consultation before its slot starts.
    TooEarly = 17,
    LabOrderNotFound = 18,
    PrescriptionNotFound = 19,
    PrescriptionExpired = 20,
    AlreadyDispensed = 21,
    RecordNotFound = 22,
    RecordExists = 23,
    TooManyViewers = 24,
    CannotRevokePatient = 25,
    /// This record kind must be created through its dedicated function.
    WrongRecordKind = 26,
}
