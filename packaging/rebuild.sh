set -euo pipefail

work=$(mktemp -d)
mkdir -p "$work/image" "$work/source/.cargo"
cp /etc/ssl/certs/ca-certificates.crt "$work/image/"
docker build -t pam-faced-builder -f packaging/Dockerfile "$work/image"
git archive HEAD | tar -x -C "$work/source"
(
    cd "$work/source"
    cargo vendor --locked vendor > .cargo/config.toml
)

docker run --rm --network none --user "$(id -u):$(id -g)" \
    -v "$(rustc --print sysroot):/rust:ro" -v "$work/source:/work" \
    pam-faced-builder bash -euc '
        cargo build --frozen --release
        cargo test --frozen --release
    '
mkdir -p target/release
cp "$work/source/target/release/"{faced-test,libpam_faced.so} target/release/
bash packaging/build.sh
