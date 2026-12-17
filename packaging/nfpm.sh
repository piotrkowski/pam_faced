set -euo pipefail

case $(uname -m) in
    x86_64) digest=494554fc9105c0bcea5c5e8e6cb9b4ac155ff5b22f27501c9e9e8d8803ca1c15 ;;
    aarch64) digest=c8fbda66464c76d0dff238ac6edbca5d818c14b333a10611f7dd9a492b7cefde ;;
    *) exit 1 ;;
esac
machine=$(uname -m)
version=2.49.2
archive="nfpm_${version}_Linux_${machine/aarch64/arm64}.tar.gz"
cd "$RUNNER_TEMP"
curl -fsSL --retry 3 "https://github.com/goreleaser/nfpm/releases/download/v$version/$archive" -o "$archive"
echo "$digest  $archive" | sha256sum -c -
tar -xzf "$archive" nfpm
