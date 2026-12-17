FROM ubuntu:22.04@sha256:f8094bc50f643efc04935a4bc01e4050c7e117cfaefc6653c8215aa876f7762f
COPY ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
RUN set -eu; \
    for suite in jammy jammy-updates jammy-security; do \
        echo "deb https://snapshot.ubuntu.com/ubuntu/20261215T000000Z $suite main"; \
    done > /etc/apt/sources.list; \
    apt-get update -qq; \
    DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends gcc libc6-dev libpam0g-dev
ENV PATH="/rust/bin:${PATH}" CARGO_HOME=/tmp/cargo
WORKDIR /work
