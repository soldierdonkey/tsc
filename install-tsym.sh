#!/bin/sh
# Rebuild the provisional interpreter, tsym, and install it on your PATH.
# For contributors, from a checkout; users install a release with install.sh.
#
# Runs `cargo install` on compiler/tsym, which builds it in release mode
# and puts the binary in cargo's bin folder (~/.cargo/bin by default).
# If that folder is not on your PATH yet, it is added to your shell's
# startup file; open a new terminal for it to take effect.
#
# Usage: ./install-tsym.sh
set -eu

root=$(cd "$(dirname "$0")" && pwd)

cargo install --path "$root/compiler/tsym" --force --locked

bin="${CARGO_HOME:-$HOME/.cargo}/bin"

case ":$PATH:" in
  *":$bin:"*)
    ;;
  *)
    case "$(basename "${SHELL:-sh}")" in
      zsh) rc="$HOME/.zshrc" ;;
      bash) rc="$HOME/.bashrc" ;;
      *) rc="$HOME/.profile" ;;
    esac
    line="export PATH=\"$bin:\$PATH\""
    if ! grep -qsF "$line" "$rc"; then
      printf '\n# Added by tsc/install-tsym.sh\n%s\n' "$line" >> "$rc"
      echo "Added $bin to PATH in $rc. Open a new terminal, or run: . $rc"
    fi
    ;;
esac

echo "Installed $bin/tsym"
