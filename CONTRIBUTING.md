# Contributing to Anyvox

Anyvox is a young project maintained by one person. Bug reports from real calls are the most useful help.

## Report a bug or suggest an idea

Look at the [known issues](docs/help.md#known-issues) first, then open an
[issue](https://github.com/Hotman75/anyvox/issues/new/choose). Never paste your Gemini API key.
For a security problem, follow [SECURITY.md](SECURITY.md) instead.

## Propose a change

1. For anything bigger than a small fix, open an issue first, so that we agree before you spend time on it.
2. Set up the project with the [Development](README.md#development) section of the README.
3. Before opening the pull request, run the same checks as the CI: format, lint and tests of the Rust
   workspace, and `npm test` in `apps/desktop` if you changed the interface.

A few rules of the code base:

- One responsibility per file. `anyvox-core` depends on no other crate of the project.
- No audio, translated text or key in logs or error messages.
- Every text of the interface exists in English and in French (`apps/desktop/src/i18n/locales`).
- Tests run on the local fake Gemini server, at no cost.

By contributing, you agree that your work is published under the [MIT licence](LICENSE).
