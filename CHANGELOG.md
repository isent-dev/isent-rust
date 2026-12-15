# Changelog

## [1.2.0](https://github.com/isent-dev/isent-rust/compare/v1.1.0...v1.2.0) (2026-12-15)


### Features

* Supply an inline image with a content ID on a single send, then reference it with `cid:` in the HTML. Attachments without a content ID stay regular downloads. ([#10](https://github.com/isent-dev/isent-rust/issues/10)) ([ccf805c](https://github.com/isent-dev/isent-rust/commit/ccf805c8b69646f147af39484f56917d340e8855))

## [1.1.0](https://github.com/isent-dev/isent-rust/compare/v1.0.1...v1.1.0) (2026-12-15)


### Features

* List or retrieve received mail and download attachments with a live full-access key. Simulate delivery, bounce, complaint or inbound events with a test-mode key without a domain restriction. No message is stored or delivered by the simulator. ([#8](https://github.com/isent-dev/isent-rust/issues/8)) ([102d119](https://github.com/isent-dev/isent-rust/commit/102d119de85c589f93ff5790ac18883656405383))

## [1.0.1](https://github.com/isent-dev/isent-rust/compare/v1.0.0...v1.0.1) (2026-12-15)


### Bug Fixes

* **events:** Expose partial automation acceptance ([4945a33](https://github.com/isent-dev/isent-rust/commit/4945a3350b79e506ab64829d2be2e7f51446893b))

## [1.0.0](https://github.com/isent-dev/isent-rust/compare/v0.1.0...v1.0.0) (2026-12-11)


### Features

* first release of isent-rust ([bc6edbe](https://github.com/isent-dev/isent-rust/commit/bc6edbe006a60cf4a18317446b6ce4bd0dbb75f0))


### Bug Fixes

* **ci:** sync isent version in temp rust-smoke Cargo.lock for --locked check ([#4](https://github.com/isent-dev/isent-rust/issues/4)) ([d2fb890](https://github.com/isent-dev/isent-rust/commit/d2fb8901b70cf9569560a92a64b21462fa9b7546))
* **release:** bump isent version in rust-smoke Cargo.lock ([#3](https://github.com/isent-dev/isent-rust/issues/3)) ([819da57](https://github.com/isent-dev/isent-rust/commit/819da57f6e6097489d299f56ebf9e74c1e09ae06))

## Changelog
