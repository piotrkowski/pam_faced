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

for image in ubuntu:22.04 debian:13; do
    check_package "$image" 'apt-get update -qq && apt-get install -y /packages/*.deb' "/usr/lib/$(uname -m)-linux-gnu/security"
done
check_package fedora:43 'dnf -y install /packages/*.rpm' /usr/lib64/security
if [[ $(uname -m) == x86_64 ]]; then
    check_package archlinux:base 'pacman -U --noconfirm /packages/*.pkg.tar.zst' /usr/lib/security
fi
