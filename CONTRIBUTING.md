# Contributing

Thanks for helping build DocSpecialCare. This repo holds the Soroban contract. The TypeScript SDK and the web app live in their own repos under [github.com/docspecialcare](https://github.com/docspecialcare).

## Before you start

1. **Get assigned first.** During a [Drips Wave](https://www.drips.network/wave/stellar), apply for the issue in the Drips Wave app; the maintainers assign one applicant there. Outside a Wave, comment on the issue to ask for it. Please don't open a PR for an issue that is assigned to someone else.
2. If you want to make a change with no issue yet, open one first and describe the change. Interface changes affect the SDK and the web app, so they need agreement before code.
3. **One issue per PR.** Link it with `Closes #<number>` and meet every item in the issue's acceptance criteria. Ask in the issue or in [Discussions](https://github.com/docspecialcare/docspecialcare-contracts/discussions) if anything is unclear; scope can be adjusted before you start.
4. **Response times.** During a Wave we aim to answer applications, questions and reviews within 24 hours; otherwise within a few days.
5. **AI tools** are fine, but you must have run, tested and understood everything you submit and be able to explain it in review. Untested or unexplained generated code will be closed (this is also a Drips Wave rule).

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
