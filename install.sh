#!/bin/sh
# Install tsym, the TSC interpreter, from a GitHub Release:
#
#   curl -fsSL https://raw.githubusercontent.com/soldierdonkey/tsc/main/install.sh | sh
#
# Downloads the prebuilt tsym for this machine (macOS or Linux, x86_64 or
# arm64), checks it against its SHA-256 checksum, and puts it in
# ~/.local/bin. If that folder is not on your PATH, it is added in your
# shell's startup file. Rerun it to update tsym.
#
# Settings, as environment variables (curl ... | TSYM_VERSION=0.1.0 sh):
#   TSYM_VERSION         the release to install, as 0.1.0 (default: the latest)
#   TSYM_INSTALL_DIR     where to put tsym (default: ~/.local/bin)
#   TSYM_NO_MODIFY_PATH  set to 1 to leave your shell's startup file alone
#   TSYM_RELEASES_URL    where releases are downloaded from (default:
#                        https://github.com/soldierdonkey/tsc/releases)
#
# Contributors building from a checkout use install-tsym.sh instead.
#
# Everything runs from main, called on the last line, so a download cut
# short runs nothing.
set -eu

say() {
  printf 'tsym installer: %s\n' "$*"
}

die() {
  printf 'tsym installer: error: %s\n' "$*" >&2
  exit 1
}

need() {
  command -v "$1" >/dev/null 2>&1 || die "needs $1, which was not found"
}

from_source="build tsym from source instead: https://github.com/soldierdonkey/tsc#running-tsc-programs"

# The Rust target name of this machine's build.
target() {
  os=$(uname -s)
  arch=$(uname -m)
  case "$os" in
    Darwin) os=apple-darwin ;;
    Linux) os=unknown-linux-musl ;;
    *) die "there is no prebuilt tsym for $os; $from_source" ;;
  esac
  case "$arch" in
    x86_64 | amd64) arch=x86_64 ;;
    arm64 | aarch64) arch=aarch64 ;;
    *) die "there is no prebuilt tsym for $arch; $from_source" ;;
  esac
  # A shell under Rosetta on Apple silicon says x86_64: take the native build.
  if [ "$os" = apple-darwin ] && [ "$arch" = x86_64 ] &&
    [ "$(sysctl -n hw.optional.arm64 2>/dev/null || true)" = 1 ]; then
    arch=aarch64
  fi
  echo "$arch-$os"
}

sha256() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | cut -d ' ' -f 1
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | cut -d ' ' -f 1
  else
    die "needs sha256sum or shasum to check the download"
  fi
}

# The startup file of the user's shell, where PATH is set.
startup_file() {
  case "$(basename "${SHELL:-sh}")" in
    zsh) echo "${ZDOTDIR:-$HOME}/.zshrc" ;;
    bash)
      if [ "$(uname -s)" = Darwin ]; then
        echo "$HOME/.bash_profile"
      else
        echo "$HOME/.bashrc"
      fi
      ;;
    *) echo "$HOME/.profile" ;;
  esac
}

add_to_path() {
  dir=$1
  case ":$PATH:" in
    *":$dir:"*) return ;;
  esac
  line="export PATH=\"$dir:\$PATH\""
  if [ "${TSYM_NO_MODIFY_PATH:-0}" = 1 ]; then
    say "$dir is not on your PATH. Add it with: $line"
    return
  fi
  rc=$(startup_file)
  if ! grep -qsF "$line" "$rc"; then
    printf '\n# Added by the tsym installer\n%s\n' "$line" >>"$rc"
    say "added $dir to PATH in $rc"
  fi
  say "open a new terminal, or run: . $rc"
}

main() {
  need curl
  need tar
  need uname
  need mktemp

  target=$(target)
  releases=${TSYM_RELEASES_URL:-https://github.com/soldierdonkey/tsc/releases}
  if [ -n "${TSYM_VERSION:-}" ]; then
    version="v${TSYM_VERSION#v}"
    url="$releases/download/$version"
  else
    version="the latest release"
    url="$releases/latest/download"
  fi
  dir=${TSYM_INSTALL_DIR:-$HOME/.local/bin}
  archive="tsym-$target.tar.gz"

  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' EXIT
  trap 'exit 130' INT TERM

  say "downloading tsym ($version) for $target"
  curl -fsSL --retry 3 "$url/$archive" -o "$tmp/$archive" ||
    die "could not download $url/$archive. Is there a release of tsym for $target? Releases: $releases"
  curl -fsSL --retry 3 "$url/$archive.sha256" -o "$tmp/$archive.sha256" ||
    die "could not download the checksum, $url/$archive.sha256"

  expected=$(cut -d ' ' -f 1 <"$tmp/$archive.sha256")
  actual=$(sha256 "$tmp/$archive")
  [ "$expected" = "$actual" ] ||
    die "the download's checksum is $actual, but the release says $expected"

  tar -xzf "$tmp/$archive" -C "$tmp"
  [ -f "$tmp/tsym" ] || die "$archive holds no tsym"

  mkdir -p "$dir"
  # Moved into place, so a tsym that is running is replaced, not overwritten.
  cp "$tmp/tsym" "$dir/tsym.new"
  chmod 755 "$dir/tsym.new"
  mv -f "$dir/tsym.new" "$dir/tsym"

  say "installed $("$dir/tsym" --version) in $dir/tsym"
  add_to_path "$dir"

  found=$(command -v tsym 2>/dev/null || true)
  if [ -n "$found" ] && [ "$found" != "$dir/tsym" ]; then
    say "note: $found comes first on your PATH, so the command tsym runs that one"
  fi
}

main "$@"
