//! Lab orders and results. The patient pays the lab fee into escrow; it is
//! released to the lab when the lab registers the encrypted result.

use soroban_sdk::{contractimpl, Address, BytesN, Env, String, Vec};

use crate::consultations;
use crate::errors::CareError;
use crate::events::{LabOrdered, LabPaid, LabResultSubmitted};
use crate::providers;
use crate::records;
use crate::storage::{self, DataKey, IndexKind};
use crate::types::{LabOrder, LabStatus, RecordKind, Role};
use crate::{DocSpecialCare, DocSpecialCareArgs, DocSpecialCareClient};

fn load(env: &Env, id: u64) -> Result<LabOrder, CareError> {
    storage::get(env, &DataKey::LabOrder(id)).ok_or(CareError::LabOrderNotFound)
}

#[contractimpl]
impl DocSpecialCare {
    /// The consulting provider orders tests from a verified lab, at the lab's
    /// listed fee. The encrypted order is readable by patient, doctor and lab.
    pub fn order_lab_test(
        env: Env,
        provider: Address,
        consultation_id: u64,
        lab: Address,
        order_record_id: String,
        order_hash: BytesN<32>,
    ) -> Result<u64, CareError> {
        provider.require_auth();
        let c = consultations::load_for_provider(&env, consultation_id, &provider)?;
        let l = providers::load_verified(&env, &lab, Role::Laboratory)?;
        storage::require_token(&env, &l.fee_token)?;
        records::insert(
            &env,
            &order_record_id,
            &c.patient,
            RecordKind::LabOrder,
            &provider,
            &order_hash,
            Some(consultation_id),
            Vec::from_array(&env, [c.patient.clone(), provider.clone(), lab.clone()]),
        )?;

        let id = storage::next_id(&env, IndexKind::LabOrder);
        storage::set(
            &env,
            &DataKey::LabOrder(id),
            &LabOrder {
                id,
                consultation_id,
                patient: c.patient.clone(),
                ordered_by: provider.clone(),
                lab: lab.clone(),
                token: l.fee_token,
                fee: l.fee,
                order_record_id,
                status: LabStatus::AwaitingPayment,
                result_record_id: None,
                created_at: env.ledger().timestamp(),
                completed_at: None,
            },
        );
        for who in [&c.patient, &provider, &lab] {
            storage::push_index(&env, IndexKind::LabOrder, who, id);
        }
        storage::bump_instance(&env);
        LabOrdered {
            id,
            patient: c.patient,
            lab,
        }
        .publish(&env);
        Ok(id)
    }

    /// Patient pays the lab fee into escrow.
    pub fn pay_lab_order(env: Env, patient: Address, lab_order_id: u64) -> Result<(), CareError> {
        patient.require_auth();
        let mut o = load(&env, lab_order_id)?;
        if o.patient != patient {
            return Err(CareError::NotParticipant);
        }
        if o.status != LabStatus::AwaitingPayment {
            return Err(CareError::InvalidStatus);
        }
        storage::escrow_in(&env, &o.token, &patient, o.fee);
        o.status = LabStatus::Paid;
        storage::set(&env, &DataKey::LabOrder(lab_order_id), &o);
        LabPaid {
            id: lab_order_id,
            amount: o.fee,
        }
        .publish(&env);
        Ok(())
    }

    /// The assigned lab registers the encrypted result (readable by patient,
    /// ordering doctor and lab) and receives the escrowed fee.
    pub fn submit_lab_result(
        env: Env,
        lab: Address,
        lab_order_id: u64,
        result_record_id: String,
        result_hash: BytesN<32>,
    ) -> Result<(), CareError> {
        lab.require_auth();
        let mut o = load(&env, lab_order_id)?;
        if o.lab != lab {
            return Err(CareError::NotParticipant);
        }
        if o.status != LabStatus::Paid {
            return Err(CareError::InvalidStatus);
        }
        records::insert(
            &env,
            &result_record_id,
            &o.patient,
            RecordKind::LabResult,
            &lab,
            &result_hash,
            Some(o.consultation_id),
            Vec::from_array(&env, [o.patient.clone(), o.ordered_by.clone(), lab.clone()]),
        )?;
        o.status = LabStatus::ResultReady;
        o.result_record_id = Some(result_record_id.clone());
        o.completed_at = Some(env.ledger().timestamp());
        storage::set(&env, &DataKey::LabOrder(lab_order_id), &o);
        storage::escrow_out(&env, &o.token, &lab, o.fee);
        LabResultSubmitted {
            id: lab_order_id,
            record_id: result_record_id,
        }
        .publish(&env);
        Ok(())
    }

    pub fn get_lab_order(env: Env, id: u64) -> Option<LabOrder> {
        storage::get(&env, &DataKey::LabOrder(id))
    }

    /// Lab orders where `account` is patient, ordering doctor or lab, newest first.
    pub fn lab_orders_for(env: Env, account: Address, offset: u32, limit: u32) -> Vec<LabOrder> {
        let mut out = Vec::new(&env);
        for id in storage::read_index(&env, IndexKind::LabOrder, &account, offset, limit).iter() {
            if let Ok(o) = load(&env, id) {
                out.push_back(o);
            }
        }
        out
    }
}
