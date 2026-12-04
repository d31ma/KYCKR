# KYCKR Machine Contracts

KYCKR's versioned machine contracts live in YCKR, not in this repository:

- schemas and examples: https://github.com/d31ma/YCKR/tree/develop/api
- rules for a contract change: YCKR's
  [`api/README.md`](https://github.com/d31ma/YCKR/tree/develop/api/README.md)

KYCKR reads the contracts through the `yckr-contracts` crate, which embeds
YCKR's `api/` files. This folder holds only this file. A change to a contract
goes to YCKR.
