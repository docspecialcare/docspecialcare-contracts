# Contributing

Thanks for helping build DocSpecialCare. This repo holds the Soroban contract. The TypeScript SDK and the web app live in their own repos under [github.com/docspecialcare](https://github.com/docspecialcare).

## Before you start

1. Choose an open issue and comment that you'd like to take it. Wait until it's assigned before starting, so two people don't do the same work.
2. If you want to make a change with no issue yet, open one first and describe the change. Interface changes affect the SDK and the web app, so they need agreement before code.

## Setup

```bash
rustup target add wasm32v1-none
# stellar-cli v30+: https://developers.stellar.org/docs/tools/cli
cargo test
stellar contract build
```

## Making a change

- Keep a PR to one issue. Small PRs are reviewed faster.
- Add unit tests in `contracts/docspecialcare/src/test/`, next to the area you changed. Test the failure cases too: use `try_*` client calls and the `assert_care_err!` macro.
- Before pushing, run:
  ```bash
  cargo fmt --all
  cargo clippy --all-targets -- -D warnings
  cargo test
  ```
- If you add or change a public function, event or error, update the README's interface table and bump `CONTRACT_VERSION` in `lib.rs`.
- Append new `CareError` variants at the end with the next free number. Never renumber existing variants, because clients match on the numbers.
- If the change touches the payment or care flow, run `./scripts/testnet-journey.sh`. It only uses testnet.

## Rules that are not negotiable

- **No plaintext medical data on-chain**: not in storage, events or error messages. Store hashes and ids only.
- Every function that changes state must `require_auth()` the account it acts for.
- Every amount that enters escrow must have exactly one path out.
- Never commit secret keys, `.env` files or real patient data. Testnet identities stay in your local stellar-cli config.

## Commit messages

Use the imperative mood and keep them short, for example `Add refund path for unpaid lab orders`. Reference the issue in the PR description, not in every commit.

## Code of conduct

Be respectful and constructive. Harassment of any kind is not tolerated. Maintainers may remove comments, PRs or contributors that break this rule.

## License

Your contributions are licensed under [Apache-2.0](LICENSE), the same as the project.
