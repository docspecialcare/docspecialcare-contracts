#!/usr/bin/env bash
# Deploys the contract to Stellar testnet and walks one patient through the
# whole care pathway with native XLM, checking escrow balances on the way.
#
#   ./scripts/testnet-journey.sh            # build, deploy a fresh contract, run
#   CONTRACT_ID=C... ./scripts/testnet-journey.sh   # reuse a deployed contract
#
# Needs: stellar-cli >= 30, network access. Creates (and friendbot-funds)
# throwaway testnet identities named dsc-*. Never point this at mainnet.
set -euo pipefail

NET=testnet
WASM=target/wasm32v1-none/release/docspecialcare.wasm
XLM=10000000 # stroops per XLM
RUN=$(date +%s)

say() { printf '\n\033[1m== %s\033[0m\n' "$*"; }
addr() { stellar keys address "$1"; }
ensure_id() {
  if ! stellar keys address "$1" >/dev/null 2>&1; then
    stellar keys generate "$1" --network "$NET" --fund >/dev/null
  else
    stellar keys fund "$1" --network "$NET" >/dev/null 2>&1 || true
  fi
}
call() { # call <source> <fn> [args...]
  local src=$1; shift
  stellar contract invoke --quiet --network "$NET" --source "$src" --id "$CONTRACT_ID" -- "$@"
}
view() { call dsc-admin "$@" ; }
balance() {
  stellar contract invoke --quiet --network "$NET" --source dsc-admin --id "$XLM_SAC" --send=no -- balance --id "$1" | tr -d '"'
}
expect_eq() { # expect_eq <label> <actual> <expected>
  if [[ "$2" != "$3" ]]; then echo "FAIL: $1: got $2, expected $3" >&2; exit 1; fi
  echo "ok: $1 = $2"
}
hash() { printf '%s' "$1" | shasum -a 256 | cut -d' ' -f1; }

say "Identities"
for who in admin gp cardio lab pharm patient; do ensure_id "dsc-$who"; done
for who in admin gp cardio lab pharm patient; do echo "dsc-$who $(addr dsc-$who)"; done

XLM_SAC=$(stellar contract id asset --asset native --network "$NET")
echo "native XLM asset contract: $XLM_SAC"

if [[ -z "${CONTRACT_ID:-}" ]]; then
  say "Build and deploy"
  stellar contract build >/dev/null 2>&1
  CONTRACT_ID=$(stellar contract deploy --quiet --network "$NET" --source dsc-admin --wasm "$WASM" -- \
    --admin "$(addr dsc-admin)" --auto_verify true --tokens "[\"$XLM_SAC\"]")
fi
echo "contract: $CONTRACT_ID"

say "Providers register (auto-verified on this testnet deployment)"
reg() { # reg <who> <role> <name> <fee-stroops>
  call "dsc-$1" register_provider --provider "$(addr dsc-$1)" --role "$2" --name "$3" \
    --specialty "General" --license_id "TEST-$1" --fee_token "$XLM_SAC" --fee "$4" >/dev/null
  echo "registered $1"
}
reg gp 0 "Dr Ada (GP)" $((1 * XLM))
reg cardio 1 "Dr Bayo (Cardiology)" $((3 * XLM))
reg lab 2 "CityLab" $((2 * XLM))
reg pharm 3 "Corner Pharmacy" 0

P=$(addr dsc-patient)
escrow0=$(balance "$CONTRACT_ID")

say "1. Patient books the GP (fee escrowed)"
NOW=$(date +%s)
SLOT=$((NOW + 20))
GP_VISIT=$(call dsc-patient book_consultation --patient "$P" --provider "$(addr dsc-gp)" --slot_start "$SLOT")
echo "consultation $GP_VISIT"
expect_eq "escrow after booking" "$(balance "$CONTRACT_ID")" "$((escrow0 + 1 * XLM))"

say "2. GP completes after the slot starts, then refers to cardiology"
while (( $(date +%s) < SLOT + 10 )); do sleep 2; done
gp_before=$(balance "$(addr dsc-gp)")
call dsc-gp complete_consultation --provider "$(addr dsc-gp)" --consultation_id "$GP_VISIT" >/dev/null
gp_after=$(balance "$(addr dsc-gp)")
# the GP also paid a transaction fee, so check the gain is close to 1 XLM
gain=$((gp_after - gp_before))
(( gain > 9900000 && gain <= 10000000 )) || { echo "FAIL: GP gained $gain stroops" >&2; exit 1; }
echo "ok: GP paid ~1 XLM (net of tx fee: $gain stroops)"
REF=$(call dsc-gp refer_to_specialist --provider "$(addr dsc-gp)" --consultation_id "$GP_VISIT" \
  --specialist "$(addr dsc-cardio)" --letter_record_id "ref-$RUN" --letter_hash "$(hash "letter-$RUN")")
echo "referral $REF"
expect_eq "specialist can read letter" "$(view can_access --record_id "ref-$RUN" --account "$(addr dsc-cardio)")" true

say "3. Patient books the cardiologist with the referral"
SP_SLOT=$(( $(date +%s) + 20 ))
SP_VISIT=$(call dsc-patient book_consultation --patient "$P" --provider "$(addr dsc-cardio)" \
  --slot_start "$SP_SLOT" --referral_id "$REF")
echo "consultation $SP_VISIT"
echo "checking a second booking with the same referral is refused..."
if call dsc-patient book_consultation --patient "$P" --provider "$(addr dsc-cardio)" \
  --slot_start "$((SP_SLOT + 3600))" --referral_id "$REF" >/dev/null 2>&1; then
  echo "FAIL: referral reused" >&2; exit 1
fi
echo "ok: referral is single-use"

say "4. Lab order, payment, result"
ORDER=$(call dsc-cardio order_lab_test --provider "$(addr dsc-cardio)" --consultation_id "$SP_VISIT" \
  --lab "$(addr dsc-lab)" --order_record_id "order-$RUN" --order_hash "$(hash "order-$RUN")")
call dsc-patient pay_lab_order --patient "$P" --lab_order_id "$ORDER" >/dev/null
call dsc-lab submit_lab_result --lab "$(addr dsc-lab)" --lab_order_id "$ORDER" \
  --result_record_id "result-$RUN" --result_hash "$(hash "result-$RUN")" >/dev/null
expect_eq "GP cannot read result yet" "$(view can_access --record_id "result-$RUN" --account "$(addr dsc-gp)")" false
call dsc-patient grant_access --patient "$P" --record_id "result-$RUN" --account "$(addr dsc-gp)" >/dev/null
expect_eq "GP can read result after grant" "$(view can_access --record_id "result-$RUN" --account "$(addr dsc-gp)")" true

say "5. Specialist completes and prescribes"
while (( $(date +%s) < SP_SLOT + 10 )); do sleep 2; done
call dsc-cardio complete_consultation --provider "$(addr dsc-cardio)" --consultation_id "$SP_VISIT" >/dev/null
RX=$(call dsc-cardio issue_prescription --prescriber "$(addr dsc-cardio)" --consultation_id "$SP_VISIT" \
  --record_id "rx-$RUN" --details_hash "$(hash "rx-$RUN")" --valid_days 30)
echo "prescription $RX"

say "6. Pharmacy: assign, quote, pay, dispense once"
call dsc-patient assign_pharmacy --patient "$P" --prescription_id "$RX" --pharmacy "$(addr dsc-pharm)" >/dev/null
call dsc-pharm quote_prescription --pharmacy "$(addr dsc-pharm)" --prescription_id "$RX" \
  --token "$XLM_SAC" --price $((15 * XLM / 10)) >/dev/null
call dsc-patient pay_prescription --patient "$P" --prescription_id "$RX" >/dev/null
call dsc-pharm dispense_prescription --pharmacy "$(addr dsc-pharm)" --prescription_id "$RX" >/dev/null
if call dsc-pharm dispense_prescription --pharmacy "$(addr dsc-pharm)" --prescription_id "$RX" >/dev/null 2>&1; then
  echo "FAIL: dispensed twice" >&2; exit 1
fi
echo "ok: second dispense refused"

expect_eq "escrow back to start" "$(balance "$CONTRACT_ID")" "$escrow0"

say "Journey complete"
echo "contract $CONTRACT_ID"
echo "explorer https://stellar.expert/explorer/testnet/contract/$CONTRACT_ID"
