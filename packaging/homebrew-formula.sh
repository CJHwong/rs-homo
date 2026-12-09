#!/bin/sh
# Writes the Homebrew formula for a release to stdout.
# Usage: homebrew-formula.sh <version> <checksums.txt>
set -eu

version="$1"
checksums="$2"
base="https://github.com/CJHwong/rs-homo/releases/download/v${version}"

sha() {
    sum=$(awk -v file="$1" '$2 == file { print $1 }' "$checksums")
    if [ -z "$sum" ]; then
        echo "no checksum for $1 in $checksums" >&2
        exit 1
    fi
    echo "$sum"
}

cat <<FORMULA
class Homo < Formula
  desc "Native macOS Markdown viewer with live streaming"
  homepage "https://github.com/CJHwong/rs-homo"
  license "MIT"

  depends_on :macos

  on_macos do
    on_arm do
      url "${base}/homo-macos-arm64"
      sha256 "$(sha homo-macos-arm64)"
    end
    on_intel do
      url "${base}/homo-macos-amd64"
      sha256 "$(sha homo-macos-amd64)"
    end
  end

  def install
    bin.install Dir["homo-macos-*"].first => "homo"
  end

  test do
    # A missing file exits before any window opens, so this runs headless.
    assert_match "no such file", shell_output("#{bin}/homo #{testpath}/missing.md 2>&1", 1)
  end
end
FORMULA
