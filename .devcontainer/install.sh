#!/bin/bash
# System packages for building and testing swoole-rs and the upstream oracle. The devcontainer image and
# CI both run this, so local and CI environments cannot drift. Extra packages a job
# needs go as arguments; --runtime loads prebuilt PHPT engines without compiling them.
# APT_CACHE (set by .github/actions/install) keeps the
# package files and indexes between CI runs, so most runs never touch the mirror.
set -eo pipefail
[ "$(id -u)" = 0 ] || exec sudo env APT_CACHE="${APT_CACHE:-}" "$0" "$@"
# Only the CI runners use mirror lists. Keep their one fallback around the whole
# installer, including the cache refresh it would run on either mirror.
if [ "${1:-}" = --runner-mirrors ]; then
    shift
    mirrors=/etc/apt/apt-mirrors.txt
    [ ! -f "$mirrors" ] || sed -i /azure/d "$mirrors"
    "$0" "$@" && exit 0
    echo "::warning::Retrying package installation against archive.ubuntu.com after the runner mirror failed"
    [ ! -f "$mirrors" ] || echo http://archive.ubuntu.com/ubuntu/ > "$mirrors"
    sed -Ei 's#https?://[a-z0-9.-]*archive\.ubuntu\.com/ubuntu/?#http://archive.ubuntu.com/ubuntu/#g' \
        /etc/apt/sources.list /etc/apt/sources.list.d/* 2>/dev/null || :
    exec "$0" "$@"
fi
php_package=php
if [ "${1:-}" = --php-series ]; then php_package="php$2"; shift 2; fi
build=true
if [ "${1:-}" = --runtime ]; then build=false; shift; fi
export DEBIAN_FRONTEND=noninteractive
# In apt.conf.d, so a job's later bare apt-get (variant.yml's valgrind) reads these indexes too (#2958).
if [ -n "$APT_CACHE" ]; then
    mkdir -p "$APT_CACHE/archives/partial" "$APT_CACHE/lists/partial"
    printf 'Dir::Cache::Archives "%s/archives";\nDir::State::Lists "%s/lists";\n' "$APT_CACHE" "$APT_CACHE" > /etc/apt/apt.conf.d/50apt-cache
fi
# The CI mirror sometimes throttles one connection for minutes; give up on a
# stalled download quickly and retry instead of waiting out apt's long default.
# apt reports a transient fetch as Ign, but also ignores optional indexes.
# A second progress line for the same item distinguishes an actual retry.
apt_run() {
    LC_ALL=C apt-get -o Acquire::http::Timeout=15 -o Acquire::https::Timeout=15 -o Acquire::Retries=5 "$@" | awk -v op="$1" '
        /^(Ign|Get|Hit|Err):[0-9]+ / {
            id = $1; sub(/^[^:]+:/, "", id)
            if (ignored[id]) print "::warning::Retrying apt " op " download for item " id " (" $2 ")"
            ignored[id] = ($1 ~ /^Ign:/)
        }
        {print; fflush()}'
}
install() {
    if $build; then
        set -- php-dev libclang-dev python3-pytest python3-pip libpcre2-dev libssl-dev libc-ares-dev zlib1g-dev \
            pkg-config cmake g++ make autoconf libgtest-dev libnghttp2-dev libpq-dev libcurl4-openssl-dev \
            libssh2-1-dev libbrotli-dev libzstd-dev unixodbc-dev firebird-dev libsqlite3-dev libffi-dev "$@"
    else
        # Shards load prebuilt engines. Keep their shared libraries and PHP extensions;
        # gcc supplies Instant Client setup's multiarch path, but no engine is compiled here.
        set -- php-cli gcc libstdc++6 libpcre2-8-0 libssl3t64 libc-ares2 zlib1g libnghttp2-14 \
            libpq5 libcurl4t64 libssh2-1t64 libbrotli1 libzstd1 libodbc2 libsqlite3-0 libffi8 "$@"
    fi
    set -- php-sqlite3 php-curl php-xml php-mbstring python3 composer git ca-certificates curl locales iproute2 procps strace "$@"
    local package packages=()
    for package do
        case "$package" in php-*) package="$php_package-${package#php-}";; esac
        packages+=("$package")
    done
    apt_run install -yq --no-install-recommends "${packages[@]}"
}
# Cached indexes (refreshed weekly by the cache key) are enough when every package
# is cached too; if one isn't and the mirror has moved on, refresh and retry once.
# A refresh can fail on one repository mid-sync while the others are fine, so only
# the install decides: as the last command of each branch, its failure stops sh.
if [ -n "$APT_CACHE" ] && ls "$APT_CACHE"/lists/*_Packages >/dev/null 2>&1; then
    install "$@" || {
        echo "::warning::Retrying package installation after refreshing cached apt indexes"
        apt_run update -q || echo "apt-get update failed; installing from the indexes there are" >&2
        install "$@"
    }
else
    apt_run update -q || echo "apt-get update failed; installing from the indexes there are" >&2
    install "$@"
fi
[ -z "$APT_CACHE" ] || chmod -R a+rX "$APT_CACHE"
# ast-grep's Python API, which tools/budget.py counts with. Ubuntu packages no ast-grep;
# jobs that skip this script read the version from this line.
if $build; then python3 -m pip install -q --root-user-action=ignore --break-system-packages ast-grep-py==0.51.3; fi
# liburing for upstream's --enable-iouring build. Upstream needs >= 2.8
# and Ubuntu 24.04 ships 2.5, so build the release upstream's own CI installs
# (scripts/install-liburing.sh) into /usr/local, where pkg-config and ld find it.
if $build && ! pkg-config --atleast-version=2.8 liburing 2>/dev/null; then
    liburing=$(mktemp -d)
    curl -fsSL --retry 5 -o "$liburing/src.tar.gz" https://github.com/axboe/liburing/archive/refs/tags/liburing-2.13.tar.gz
    echo "618e34dbea408fc9e33d7c4babd746036dbdedf7fce2496b1178ced0f9b5b357  $liburing/src.tar.gz" | sha256sum -c -
    tar -xzf "$liburing/src.tar.gz" -C "$liburing" --strip-components=1
    (cd "$liburing" && ./configure --prefix=/usr/local >/dev/null && make -j"$(nproc)" install >/dev/null)
    ldconfig
    rm -rf "$liburing"
fi
# Locales some original PHPTs switch to.
localedef -i en_US -f ISO-8859-1 en_US.ISO8859-1
localedef -i tr_TR -f ISO-8859-9 tr_TR.ISO8859-9
localedef -i tr_TR -f UTF-8 tr_TR.UTF-8
