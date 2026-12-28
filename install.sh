#!/bin/sh
set -eu

cd "$(dirname "$0")"
cargo build --release --locked
binary="${CARGO_TARGET_DIR:-target}/release/docker-client"
id=com.parth.genet

case "$(uname -s)" in
    Linux)
        data="${XDG_DATA_HOME:-$HOME/.local/share}"
        app="$data/genet"
        desktop="$data/applications/$id.desktop"
        mkdir -p "$app" "$data/applications"
        install -m 755 "$binary" "$app/genet"
        for size in 16 32 48 64 128 256 512; do
            icons="$data/icons/hicolor/${size}x${size}/apps"
            mkdir -p "$icons"
            install -m 644 "assets/icons/genet-$size.png" "$icons/$id.png"
        done
        # The desktop launcher runs independently of the shell's PATH.
        path=$(printf '%s' "$app/genet" | sed 's/[%]/%%/g; s/[&|]/\\&/g')
        sed "s|^Exec=genet$|Exec=\"$path\"|" "packaging/$id.desktop" > "$desktop"
        if command -v desktop-file-validate >/dev/null; then
            desktop-file-validate "$desktop"
        fi
        printf 'Open Genet from your application menu.\n'
        ;;
    Darwin)
        app="$HOME/Applications/Genet.app"
        contents="$app/Contents"
        mkdir -p "$contents/MacOS" "$contents/Resources"
        install -m 755 "$binary" "$contents/MacOS/genet"
        install -m 644 packaging/Info.plist "$contents/Info.plist"
        plutil -lint "$contents/Info.plist"

        temp=$(mktemp -d)
        trap 'rm -rf "$temp"' EXIT
        icons="$temp/Genet.iconset"
        mkdir "$icons"
        for size in 16 32 128 256 512; do
            cp "assets/icons/genet-$size.png" "$icons/icon_${size}x${size}.png"
            double=$((size * 2))
            cp "assets/icons/genet-$double.png" "$icons/icon_${size}x${size}@2x.png"
        done
        iconutil -c icns "$icons" -o "$contents/Resources/Genet.icns"
        codesign --force --sign - "$app"
        codesign --verify "$app"
        printf 'Open %s in Finder.\n' "$app"
        ;;
    *)
        printf 'Genet supports Linux and macOS.\n' >&2
        exit 1
        ;;
esac
