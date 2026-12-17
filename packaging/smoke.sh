set -euo pipefail

check_package() {
    docker run --rm --volume "$PWD/dist:/packages:ro" "$1" bash -euc "
        $2
        test -x /usr/bin/faced-test
        test -f $3/pam_faced.so
        for file in /usr/bin/faced-test $3/pam_faced.so; do
            result=\$(ldd -r \"\$file\" 2>&1)
            echo \"\$result\"
            if grep -Eq 'not found|undefined symbol' <<<\"\$result\"; then exit 1; fi
        done"
}

for image in ubuntu:22.04@sha256:f8094bc50f643efc04935a4bc01e4050c7e117cfaefc6653c8215aa876f7762f debian:13@sha256:3cda3ca472ce45507a5109c6a3907093e24d9ae67d55954c9a07a45665dafba2; do
    check_package "$image" 'apt-get update -qq && apt-get install -y /packages/*.deb' "/usr/lib/$(uname -m)-linux-gnu/security"
done
check_package fedora:43@sha256:f01112b9a1f1d0504ad962d9adfa401425033f8ab067e0a821904ebdde5b8ca5 'dnf -y install /packages/*.rpm' /usr/lib64/security
if [[ $(uname -m) == x86_64 ]]; then
    check_package archlinux:base@sha256:41533ff3bb032b592d715e3b9cb77853bb2135778af096eb618cec6e80eac08c 'pacman -U --noconfirm /packages/*.pkg.tar.zst' /usr/lib/security
fi
