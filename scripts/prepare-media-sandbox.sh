#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MEDIA_ROOT="/tmp/rv-media"
MODE="copy"
PROFILE_CONFIG=""

usage() {
    cat <<'EOF'
usage: prepare-media-sandbox.sh [--media-root <path>] [--mode copy|symlink] [--profile-config <path>] [--placeholders] [media files...]

examples:
  ./scripts/prepare-media-sandbox.sh --placeholders
  ./scripts/prepare-media-sandbox.sh ~/Downloads/ubuntu.iso ~/Downloads/alpine.img
  ./scripts/prepare-media-sandbox.sh --mode symlink --media-root /tmp/my-media ~/isos/*.iso
    ./scripts/prepare-media-sandbox.sh --profile-config config/boot-menu-profiles.json --placeholders

notes:
  - If no media files are provided, placeholder files are created.
  - Placeholder files are for scan/menu development only, not for real boot testing.
EOF
}

create_placeholders() {
    mkdir -p "$MEDIA_ROOT/iso" "$MEDIA_ROOT/img" "$MEDIA_ROOT/wim"
    dd if=/dev/zero of="$MEDIA_ROOT/iso/demo-ubuntu.iso" bs=1K count=16 status=none
    dd if=/dev/zero of="$MEDIA_ROOT/img/demo-alpine.img" bs=1K count=16 status=none
    dd if=/dev/zero of="$MEDIA_ROOT/wim/demo-winpe.wim" bs=1K count=16 status=none
    printf "[info] created placeholder media files under %s\n" "$MEDIA_ROOT"
}

copy_or_link() {
    local src="$1"
    local base
    base="$(basename "$src")"
    local dst="$MEDIA_ROOT/$base"

    case "$MODE" in
        copy)
            cp -f "$src" "$dst"
            ;;
        symlink)
            ln -sfn "$src" "$dst"
            ;;
        *)
            printf "[fail] invalid mode: %s\n" "$MODE"
            exit 2
            ;;
    esac
}

want_placeholders=0
declare -a sources=()

while [[ $# -gt 0 ]]; do
    case "$1" in
        --media-root)
            MEDIA_ROOT="$2"
            shift 2
            ;;
        --mode)
            MODE="$2"
            shift 2
            ;;
        --placeholders)
            want_placeholders=1
            shift
            ;;
        --profile-config)
            PROFILE_CONFIG="$2"
            shift 2
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        --)
            shift
            while [[ $# -gt 0 ]]; do
                sources+=("$1")
                shift
            done
            ;;
        *)
            sources+=("$1")
            shift
            ;;
    esac
done

mkdir -p "$MEDIA_ROOT"

if [[ ${#sources[@]} -eq 0 || $want_placeholders -eq 1 ]]; then
    create_placeholders
fi

if [[ ${#sources[@]} -gt 0 ]]; then
    for src in "${sources[@]}"; do
        if [[ ! -f "$src" ]]; then
            printf "[warn] skipping missing file: %s\n" "$src"
            continue
        fi

        ext="${src##*.}"
        ext="$(printf '%s' "$ext" | tr '[:upper:]' '[:lower:]')"
        case "$ext" in
            iso|img|wim)
                copy_or_link "$src"
                printf "[ok] added %s\n" "$src"
                ;;
            *)
                printf "[warn] skipping unsupported extension: %s\n" "$src"
                ;;
        esac
    done
fi

printf "[step] generating grub menu from media root\n"
build_menu_cmd=(
    cargo run --quiet -p rv-cli -- build-boot-menu
    --media-root "$MEDIA_ROOT"
    --output "$MEDIA_ROOT/boot/grub/grub.cfg"
)

if [[ -n "$PROFILE_CONFIG" ]]; then
    build_menu_cmd+=(--profile-config "$PROFILE_CONFIG")
fi

"${build_menu_cmd[@]}"

printf "[pass] media sandbox ready: %s\n" "$MEDIA_ROOT"
printf "[info] menu file: %s\n" "$MEDIA_ROOT/boot/grub/grub.cfg"
printf "[info] list media files:\n"
find "$MEDIA_ROOT" -maxdepth 3 -type f \( -name '*.iso' -o -name '*.img' -o -name '*.wim' -o -name 'grub.cfg' \) | sort