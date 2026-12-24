# Contributing

Issues and pull requests are welcome, in German or English.

Before a pull request:

```sh
cargo fmt --all -- --check
cargo clippy --no-deps -p lootwaage-core -p lootwaage-cli -p lootwaage-app --all-targets -- -D warnings
cargo test
```

- **Simple wins.** One key, one answer, at most three reasons. Things we leave out on purpose: item lexicon, guides,
  speedrun timers, filter editor.
- **GGG's rules.** No memory reading, no automation. One key press is one action. Respect the trade site's rate limits.
- **Texts** exist in German and English: `crates/core/src/text.rs` and `crates/app/ui/i18n.js`.
- **`vendor/`** holds other people's code. Report problems there upstream, and keep `THIRD-PARTY.md` up to date.
- Don't copy code from tools whose licence doesn't allow it.
- Never post your whole settings file: it contains your build.
