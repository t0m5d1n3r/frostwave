# Contributing

Thanks for helping. English and German are both fine.

## Report a device

This helps most. In the app, open the System page and use **No control yet**: it reads the technical details by itself, shows them to you and opens the form. Without the app, choose **Device report** under [New issue](https://github.com/t0m5d1n3r/frostwave/issues/new/choose) and say what works and what does not.

## Change the code

1. For anything larger than a small fix, open an issue first.
2. Run `cargo test`. The tests need no real devices.
3. Keep both languages complete: interface text uses `tx("Deutsch", "English")` side by side.
4. Say in the pull request which hardware you tested on.

The code uses German names and comments. English in new code is fine.

## Rules for hardware access

- Write only to devices whose protocol is documented or that you have tested yourself. Name the source.
- Never write to an unknown fan chip.
- New cooling devices stay off by default until someone has confirmed them on real hardware.
- Detection only reads.

By contributing you agree that your work is licensed under GPL-2.0-or-later.
