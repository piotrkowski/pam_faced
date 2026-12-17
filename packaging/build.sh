set -euo pipefail

export VERSION
VERSION=$(cargo metadata --locked --no-deps --format-version 1 | jq -er '.packages[0].version')
if [[ ${GITHUB_REF_TYPE:-} == tag && $GITHUB_REF_NAME != "v$VERSION" ]]; then
    echo "Expected tag v$VERSION" >&2
    exit 1
fi

export ARCH PAM_DIR
case $(uname -m) in
    x86_64) ARCH=amd64 ;;
    aarch64) ARCH=arm64 ;;
    *) exit 1 ;;
esac

export SOURCE_DATE_EPOCH
SOURCE_DATE_EPOCH=$(git log -1 --format=%ct)

mkdir -p dist
for format in deb rpm archlinux; do
    case $format in
        deb) PAM_DIR="/usr/lib/$(uname -m)-linux-gnu/security" ;;
        rpm) PAM_DIR=/usr/lib64/security ;;
        archlinux)
            [[ $ARCH == amd64 ]] || continue
            PAM_DIR=/usr/lib/security
            ;;
    esac
    nfpm package -f packaging/nfpm.yaml -p "$format" -t dist/
done
