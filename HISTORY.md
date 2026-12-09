# History

## 1.0.1

- buttercandy runs on macOS 11 and later; 1.0.0 needed macOS 14.2. Capturing system audio needs macOS 14.6 or newer: on an older Mac the System audio card stays in place, dimmed, saying what it needs, while music files, the demo track and the microphone all work.
- buttercandy is on Homebrew: `brew install --cask ptweezy/tap/buttercandy`. `brew upgrade` and the app's own updates work together, and `brew uninstall --zap buttercandy` also removes its preferences and saved window state.
- The macOS disk image was updated.
- A button that can't be used still shows its tip when the pointer rests on it, saying what it does or why it can't be used.
- New command-line options: `--oldest` draws the interface as the oldest supported system shows it, with what that system lacks dimmed, and `--dmg-background` saves the picture behind the disk image's window.

## 1.0.0

Initial release with 17 themes.
