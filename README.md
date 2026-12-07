# docspecialcare-contracts

[![CI](https://github.com/docspecialcare/docspecialcare-contracts/actions/workflows/ci.yml/badge.svg)](https://github.com/docspecialcare/docspecialcare-contracts/actions/workflows/ci.yml) [![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE) [![Live demo](https://img.shields.io/badge/demo-testnet-0f766e.svg)](https://docspecialcare-web.vercel.app) [![Stellar Wave](https://img.shields.io/badge/Drips-Stellar%20Wave-6b21a8.svg)](https://www.drips.network/wave/stellar)

Soroban smart contract for **DocSpecialCare**, a care pathway on Stellar that runs from a GP visit to a specialist, a lab test and the pharmacy, with every payment held in escrow until the service is delivered.

```
book GP (fee escrowed) ─▶ GP completes (fee released) ─▶ GP refers to specialist
  ─▶ patient books specialist with the referral ─▶ specialist orders a lab test
  ─▶ patient pays lab (escrowed) ─▶ lab posts result (fee released, access granted)
  ─▶ specialist prescribes ─▶ patient picks a pharmacy ─▶ pharmacy quotes
  ─▶ patient pays (escrowed) ─▶ pharmacy dispenses once (payment released)
```

Part of the DocSpecialCare project:

| Repo | What it is |
|---|---|
| **docspecialcare-contracts** (this) | Soroban contract (Rust) |
| [docspecialcare-sdk](https://github.com/docspecialcare/docspecialcare-sdk) | TypeScript bindings and client-side encryption |
| [docspecialcare-web](https://github.com/docspecialcare/docspecialcare-web) | Next.js app for patients, clinicians and partners |

## Privacy model

Full design and threat model across the contract, SDK and app: [design doc](https://github.com/docspecialcare/docspecialcare-sdk/blob/main/docs/design.md).

**No plaintext medical data is stored on-chain.** Clinical content (consult notes, referral letters, lab orders and results, prescriptions) is encrypted in the browser and stored off-chain. For each record the contract stores only:

- a record id and the sha-256 of the ciphertext, so anyone can check it was not altered;
- the patient, the uploader, and the **access list** of accounts allowed to receive the decryption key;
- each user's public x25519 encryption key, so others can wrap record keys for them.

The patient always keeps access to their records. Only the patient can grant or revoke access. The care flow grants access automatically to the people who need it: the specialist gets the referral letter, the lab gets the order, and the pharmacy the patient picks gets the prescription.

Revoking access removes the account from the list, so clients stop serving it the wrapped key. It cannot un-share anything the account already decrypted.

## Payments

Fees are paid with Stellar Asset Contract tokens (native XLM, USDC, …) from an allow list the admin manages. Each provider sets their fee and token when they register. Every amount leaves escrow at most once:

| Flow | Into escrow | Out of escrow |
|---|---|---|
| Consultation | `book_consultation` (patient) | `complete_consultation` → provider, or `cancel_consultation` → patient |
| Lab test | `pay_lab_order` (patient) | `submit_lab_result` → lab |
| Prescription | `pay_prescription` (patient) | `dispense_prescription` → pharmacy |

There is no refund yet for a paid lab test or prescription that is never delivered: those funds can only go to the lab or pharmacy. Tracked in [#1](https://github.com/docspecialcare/docspecialcare-contracts/issues/1) and [#2](https://github.com/docspecialcare/docspecialcare-contracts/issues/2).

Cancellation rules: the provider can cancel at any time. The patient can cancel before the slot starts, or after a 24-hour no-show grace period. Every cancellation is a full refund. If the booking used a referral, the patient gets the referral back and can rebook with it.

## Contract interface

Each function that changes state takes the account that acts as its first argument and requires that account's signature.

| Area | Functions |
|---|---|
| Admin | `__constructor(admin, auto_verify, tokens)`, `set_admin`, `verify_provider`, `set_auto_verify`, `set_token_allowed`, `upgrade` |
| Providers | `register_provider`, `get_provider`, `list_providers`, `provider_count` |
| Encryption keys | `set_encryption_key`, `get_encryption_key` |
| Consultations | `book_consultation`, `complete_consultation`, `cancel_consultation`, `get_consultation`, `consultations_for`, `is_slot_booked`, `booked_slots` |
| Referrals | `refer_to_specialist`, `get_referral`, `referrals_for` |
| Lab | `order_lab_test`, `pay_lab_order`, `submit_lab_result`, `get_lab_order`, `lab_orders_for` |
| Prescriptions | `issue_prescription`, `assign_pharmacy`, `quote_prescription`, `pay_prescription`, `dispense_prescription`, `get_prescription`, `prescriptions_for` |
| Records | `add_record`, `grant_access`, `revoke_access`, `get_record`, `can_access`, `records_for`, `record_index_len` |
| Info | `version`, `admin`, `auto_verify`, `is_token_allowed` |

List views (`*_for`, `list_providers`) take `offset` and `limit`, with a maximum of 50 per page, and return newest first. `records_for` leaves out records whose access was revoked, so a page can be short or even empty before the end. To page through all of them, use `record_index_len` as the end. Errors are typed: see [`errors.rs`](contracts/docspecialcare/src/errors.rs). Consultation, referral, lab, prescription, provider and record-access changes publish events (see [`events.rs`](contracts/docspecialcare/src/events.rs)); admin configuration changes don't yet ([#9](https://github.com/docspecialcare/docspecialcare-contracts/issues/9)). No event carries medical content.

Timestamps are unix seconds from the ledger.

## Layout

```
contracts/docspecialcare/src/
  lib.rs            contract type, constructor, admin
  providers.rs      registration, verification, encryption keys
  consultations.rs  booking + fee escrow
  referrals.rs      physician -> specialist referrals
  labs.rs           lab orders, payment, results
  prescriptions.rs  prescriptions, pharmacy quote/pay/dispense
  records.rs        record pointers and access list
  storage.rs        storage keys, TTL, per-account indexes, token transfers
  types.rs errors.rs events.rs
  test/             unit tests, one file per area + a full journey
scripts/testnet-journey.sh   deploy to testnet and run the whole pathway
```

## Build and test

Requirements: Rust (stable) with the `wasm32v1-none` target, and [stellar-cli](https://developers.stellar.org/docs/tools/cli) **v30 or newer** (soroban-sdk 30 requires it).

```bash
rustup target add wasm32v1-none
cargo test                 # unit tests
stellar contract build     # -> target/wasm32v1-none/release/docspecialcare.wasm
```

### Run the whole journey on testnet

```bash
./scripts/testnet-journey.sh
```

The script creates throwaway `dsc-*` identities and funds them with friendbot. It deploys a fresh contract with the native XLM asset contract allowed and auto-verify on, then walks one patient through every step, checking escrow balances along the way. To reuse an existing deployment, set `CONTRACT_ID=C...`.

### Deploy manually

```bash
XLM=$(stellar contract id asset --asset native --network testnet)
stellar contract deploy --network testnet --source <admin> \
  --wasm target/wasm32v1-none/release/docspecialcare.wasm -- \
  --admin <admin-address> --auto_verify false --tokens "[\"$XLM\"]"
```

On a real deployment, leave `auto_verify` off and verify providers with `verify_provider` after checking their licence.

## Status

Early development, **testnet only**. The contract has not been audited. Do not use it with real funds or real patient data.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Issues labelled `good first issue` are scoped for newcomers.

## Releases

Each tag `vX.Y.Z` runs [`release.yml`](.github/workflows/release.yml), which builds the wasm in CI and attaches `docspecialcare_vX.Y.Z.wasm`, its SHA-256 and a signed build-provenance attestation to the [GitHub release](https://github.com/docspecialcare/docspecialcare-contracts/releases). The wasm records its source repo and tag in its metadata. To verify a download:

```bash
gh attestation verify docspecialcare_v0.1.0.wasm -R docspecialcare/docspecialcare-contracts
stellar contract info meta --wasm docspecialcare_v0.1.0.wasm   # source_repo, source_ref
```

### Upgrading a deployment to a release

`upgrade` keeps the contract address and all stored data. Newly uploaded code gets only the minimum lifetime, and the contract extends its code along with its instance on the next call, so the first user after an upgrade would pay the code's rent. Extend it once as the admin right after upgrading:

```bash
HASH=$(stellar contract upload --network testnet --source <admin> --wasm docspecialcare_v0.1.0.wasm)
stellar contract invoke --network testnet --source <admin> --id <contract> -- upgrade --new_wasm_hash $HASH
stellar contract extend --network testnet --source <admin> --wasm-hash $HASH --durability persistent --ledgers-to-extend 535679
```

The public testnet deployment `CDYT3P5MA5RR3Y32YKO7BV2BMDUWLED7HCHLVFZKCVJ3V2FEY554H5HH` runs the v0.1.0 release (code hash `1df184d8…de91cd`, the release's SHA-256).

## Roadmap

See the [project roadmap](https://github.com/docspecialcare/.github/blob/main/ROADMAP.md) and the issues labelled `good first issue`.

## License

[Apache-2.0](LICENSE)
