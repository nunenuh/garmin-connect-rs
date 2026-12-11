# Documentation

| Read | When |
|---|---|
| [README](../README.md) | What this is, install, a first program, how it is checked. |
| [Guide](guide.md) | Login and token reuse, the MFA login, reads and day arguments, typed responses, errors, rate limits, testing, writes. Also the front page on [docs.rs](https://docs.rs/garmin-connect). |
| [Reads](reads.md) · [Writes](writes.md) | Every method, with what it does and whether it has a typed form or ran on a real account. Generated from the doc comments. |
| [Endpoints](endpoints.md) | The Garmin paths behind each method, and how each was confirmed. |
| [Stability](stability.md) | What semver covers in 1.x, what it does not, the MSRV rule, what is checked before a release. |
| [Releasing](releasing.md) | How a release is built and published, and how to verify one (provenance, SBOM, signed tag). |
| [Real-account verification](real-account.md) | How the writes were run against a real account and reverted, what was found, what did not run. |
| [Architecture](architecture.md) | Where code lives and how a request travels. |
| [FAQ](faq.md) | Short answers: MFA, tokens, rate limits, `garmin.cn`, why `Value`, what breaks when Garmin changes something. |
| [CHANGELOG](../CHANGELOG.md) | What changed in each release. |
| [Contributing](../CONTRIBUTING.md) · [Code of Conduct](../CODE_OF_CONDUCT.md) · [Security](../SECURITY.md) · [Support](../SUPPORT.md) | Taking part. |
