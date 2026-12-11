# Getting help

| You want to | Do this |
|---|---|
| Learn how to use the crate | Read the [guide](docs/guide.md) (also on [docs.rs](https://docs.rs/garmin-connect)), the [FAQ](docs/faq.md) and the runnable [examples](examples/). |
| Find a method | [`docs/reads.md`](docs/reads.md), [`docs/writes.md`](docs/writes.md), [`docs/endpoints.md`](docs/endpoints.md). |
| Ask a question | GitHub Discussions if they are on, otherwise an [issue](https://github.com/nunenuh/garmin-connect-rs/issues/new/choose) with the *question* template. |
| Report a bug | An [issue](https://github.com/nunenuh/garmin-connect-rs/issues/new/choose) with the *bug report* template. |
| Report a Garmin change (a method now fails with an HTTP error) | The same template: say the method, the status and the version, and what the website does now. |
| Report a security problem | [SECURITY.md](SECURITY.md). Not a public issue. |

## What helps us help you

- the crate version (`cargo tree -i garmin-connect`) and your Rust version;
- the method you called and the error text, **without** tokens, passwords, display names or
  personal data;
- whether it worked before.

This is an unofficial client for undocumented endpoints, kept up by volunteers. Garmin can change
or remove an endpoint without notice, and no one here can speak for Garmin or help with an
account, a device or a subscription: use Garmin's support for those.
