# Localization

The source catalogs are `locales/en.json`, `locales/zh-CN.json` and `locales/ja.json`. English is the fallback language and the default repository README. The app defaults to the system language when supported.

To update a message:

1. Keep the existing key stable, or add a descriptive `ui_...` key to all three catalogs.
2. Translate the whole message, preserving named placeholders such as `{count}`.
3. Run `python scripts/generate_locales.py`.
4. Commit the catalogs and generated Rust/Android files together.
5. Run `python scripts/generate_locales.py --check` and relevant client tests.

The generator checks matching keys, nonempty translations and matching placeholders. Generated resources contain static Android `R.string` references so resource shrinking retains the strings used by the language selector. Kotlin/GPUI code supplies dynamic values separately; formatting does not recursively interpret values.

Do not pass record fields through a translation lookup. Passwords, titles, usernames, URLs and notes must remain byte-for-byte unchanged by language selection. Native core errors are English operation messages translated only at the client boundary. App preferences are not stored in `.pvault`.

Review English, Chinese and Japanese at the minimum window size and with Android font scaling. Preserve a readable master-password fallback when pattern gestures are inaccessible. The OS controls the language of native file pickers and system clipboard menus.
