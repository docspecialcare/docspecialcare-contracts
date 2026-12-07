# Security policy

This contract is in early development and runs on **testnet only**. It has not been audited.

## Reporting a vulnerability

Please report vulnerabilities privately through [GitHub security advisories](https://github.com/docspecialcare/docspecialcare-contracts/security/advisories/new). Do not open a public issue.

Include the affected function, the impact (for example funds stuck or released to the wrong account, access granted without the patient's consent, or medical data exposed) and steps to reproduce. A failing unit test is ideal.

We aim to acknowledge reports within 72 hours.

## In scope

- Escrowed funds that can be stolen, frozen or released twice
- Bypassing `require_auth`, or acting as another patient or provider
- Changing a record's access list without the patient's consent
- Anything that puts plaintext medical data on-chain
