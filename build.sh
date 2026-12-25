#!/usr/bin/env bash
# Pico 2 SBUS RC kontrolcü — derleme / test / yükleme betiği
#
#   ./build.sh            firmware'i derle (build/rc_controller.uf2)
#   ./build.sh host       bilgisayar aracını derle (host/target/release/picoctl)
#   ./build.sh app        masaüstü uygulamasını derle (host/target/release/pico-rc)
#   ./build.sh test       host testlerini çalıştır (C + cargo test)
#   ./build.sh all        testler + firmware
#   ./build.sh flash      testler + firmware, sonra karta yükle (picoctl flash)
#   ./build.sh monitor    canlı durumu izle (picoctl status; Ctrl+C ile çık)
#   ./build.sh clean      build klasörlerini sil
#
# PICO_SDK_PATH ayarlı değilse ~/pico-sdk kullanılır.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BUILD="$ROOT/build"
BUILD_HOST="$ROOT/build-host"
UF2="$BUILD/rc_controller.uf2"
HOST_MANIFEST="$ROOT/host/Cargo.toml"
PICOCTL="$ROOT/host/target/release/picoctl"
APP="$ROOT/host/target/release/pico-rc"
export PICO_SDK_PATH="${PICO_SDK_PATH:-$HOME/pico-sdk}"

die() { echo "HATA: $*" >&2; exit 1; }
info() { echo "==> $*"; }

build_fw() {
    [ -f "$PICO_SDK_PATH/pico_sdk_init.cmake" ] || die "Pico SDK bulunamadı: $PICO_SDK_PATH (PICO_SDK_PATH ayarla)"
    command -v arm-none-eabi-gcc >/dev/null || die "arm-none-eabi-gcc yok: sudo pacman -S arm-none-eabi-gcc arm-none-eabi-newlib"
    info "Firmware derleniyor"
    cmake -S "$ROOT" -B "$BUILD" -DPICO_BOARD=pico2 >/dev/null
    cmake --build "$BUILD" -j"$(nproc)"
    info "Hazır: $UF2"
}

run_tests() {
    info "Host testleri çalışıyor"
    cmake -S "$ROOT/test" -B "$BUILD_HOST" >/dev/null
    cmake --build "$BUILD_HOST" -j"$(nproc)"
    ctest --test-dir "$BUILD_HOST" --output-on-failure
    if command -v cargo >/dev/null; then
        info "Rust testleri çalışıyor"
        cargo test --manifest-path "$HOST_MANIFEST"
    else
        info "cargo yok, Rust testleri atlandı (rustup: https://rustup.rs)"
    fi
}

build_host() {
    if ! command -v cargo >/dev/null; then
        echo "UYARI: cargo yok: rustup ile Rust kur (https://rustup.rs)" >&2
        return 1
    fi
    info "picoctl derleniyor"
    cargo build --release --manifest-path "$HOST_MANIFEST" || return 1
}

build_app() {
    if ! command -v cargo >/dev/null; then
        echo "UYARI: cargo yok: rustup ile Rust kur (https://rustup.rs)" >&2
        return 1
    fi
    info "Masaüstü uygulaması derleniyor"
    cargo build --release --manifest-path "$HOST_MANIFEST" -p pico-rc-app || return 1
    info "Hazır: $APP"
}

pico_tty() {
    local d
    for d in /dev/ttyACM*; do
        [ -e "$d" ] || continue
        if udevadm info -q property -n "$d" 2>/dev/null | grep -q '^ID_VENDOR_ID=2e8a$'; then
            echo "$d"
            return 0
        fi
    done
    return 1
}

boot_drive() { lsblk -rno PATH,LABEL 2>/dev/null | awk '$2=="RP2350"{print $1; exit}'; }

wait_boot_drive() { # $1: saniye
    local i dev
    for ((i = 0; i < $1 * 2; i++)); do
        dev="$(boot_drive)"
        if [ -n "$dev" ]; then echo "$dev"; return 0; fi
        sleep 0.5
    done
    return 1
}

flash() {
    [ -f "$UF2" ] || die "$UF2 yok, önce derle"
    if build_host; then
        "$PICOCTL" flash "$UF2"
        return
    fi
    info "picoctl derlenemedi; eski yükleme akışı kullanılıyor"
    flash_legacy
}

flash_legacy() {
    local dev tty mnt
    dev="$(boot_drive)"
    if [ -z "$dev" ]; then
        if tty="$(pico_tty)" && [ -w "$tty" ]; then
            info "Kart çalışıyor ($tty): 1200 baud ile BOOTSEL moduna alınıyor"
            stty -F "$tty" 1200 || true
            dev="$(wait_boot_drive 15)" || die "Kart BOOTSEL moduna geçmedi"
        else
            [ -n "${tty:-}" ] && echo "Not: $tty yazılabilir değil (uucp grubuna ekleyip yeniden oturum aç)."
            info "BOOTSEL düğmesine basılı tutarak kartı tak (30 sn bekleniyor)"
            dev="$(wait_boot_drive 30)" || die "RP2350 sürücüsü bulunamadı"
        fi
    fi
    mnt="$(findmnt -n -o TARGET "$dev" || true)"
    if [ -z "$mnt" ]; then
        udisksctl mount -b "$dev" >/dev/null
        mnt="$(findmnt -n -o TARGET "$dev")"
    fi
    info "Yükleniyor: $mnt"
    cp "$UF2" "$mnt/"
    sync
    info "Yüklendi; kart yeniden başlıyor"
}

monitor() {
    [ -x "$PICOCTL" ] || build_host || die "picoctl derlenemedi"
    case "${1:-}" in /dev/*) set -- --port "$@" ;; esac
    "$PICOCTL" "$@" status
}

case "${1:-build}" in
    build)   build_fw ;;
    test)    run_tests ;;
    all)     run_tests; build_fw ;;
    flash)   run_tests; build_fw; flash ;;
    app)     build_app || die "pico-rc derlenemedi" ;;
    host)    build_host || die "picoctl derlenemedi" ;;
    monitor) shift; monitor "$@" ;;
    clean)   rm -rf "$BUILD" "$BUILD_HOST"; info "Temizlendi" ;;
    -h|--help|help) sed -n '2,13p' "$0" | sed 's/^# \{0,1\}//' ;;
    *) die "Bilinmeyen komut: $1 (./build.sh help)" ;;
esac
