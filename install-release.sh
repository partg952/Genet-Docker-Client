#!/bin/sh
set -eu

# Keep the entire installer in a function so a truncated download cannot run it.
install_genet() {
    id=com.parth.genet
    os=$(uname -s)
    temp=$(mktemp -d)
    trap 'rm -rf "$temp"' EXIT
    if [ "${1:-}" = "--source" ]; then
        resources=.
        binary="${CARGO_TARGET_DIR:-target}/release/docker-client"
    else
        arch=$(uname -m)
        case "$os:$arch" in
            Linux:x86_64) platform=linux-x86_64 ;;
            Darwin:arm64) platform=macos-arm64 ;;
            Darwin:x86_64) platform=macos-x86_64 ;;
            *)
                printf 'No Genet release for %s (%s).\n' "$os" "$arch" >&2
                exit 1
                ;;
        esac

        version=v0.1.0
        repo=partg952/Genet-Docker-Client
        # The release archives contain only the executable. Pin the desktop
        # files and icons to the revision that provides the source installer.
        revision=8c14a7d65c7810e4eee4e3a6cda0aa9464fdd0d9
        files="https://raw.githubusercontent.com/$repo/$revision"
        archive="genet-$version-$platform.tar.gz"
        printf 'Downloading Genet %s for %s…\n' "$version" "$platform"
        curl -fsSL "https://github.com/$repo/releases/download/$version/$archive" -o "$temp/$archive"
        tar -xzf "$temp/$archive" -C "$temp" genet
        binary="$temp/genet"
        resources="$temp"
        mkdir -p "$resources/assets/icons" "$resources/packaging"
        case "$os" in
            Linux) metadata="$id.desktop"; sizes="16 32 48 64 128 256 512" ;;
            Darwin) metadata=Info.plist; sizes="16 32 64 128 256 512 1024" ;;
        esac
        curl -fsSL "$files/packaging/$metadata" -o "$resources/packaging/$metadata"
        for size in $sizes; do
            icon="assets/icons/genet-$size.png"
            curl -fsSL "$files/$icon" -o "$resources/$icon"
        done
    fi

    case "$os" in
        Linux)
            data="${XDG_DATA_HOME:-$HOME/.local/share}"
            app="$data/genet"
            desktop="$data/applications/$id.desktop"
            mkdir -p "$app" "$data/applications"
            install -m 755 "$binary" "$app/genet"
            for size in 16 32 48 64 128 256 512; do
                icons="$data/icons/hicolor/${size}x${size}/apps"
                mkdir -p "$icons"
                install -m 644 "$resources/assets/icons/genet-$size.png" "$icons/$id.png"
            done
            # The desktop launcher runs independently of the shell's PATH.
            path=$(printf '%s' "$app/genet" | sed 's/[%]/%%/g; s/[&|]/\\&/g')
            sed "s|^Exec=genet$|Exec=\"$path\"|" "$resources/packaging/$id.desktop" > "$temp/$id.desktop"
            if command -v desktop-file-validate >/dev/null; then
                desktop-file-validate "$temp/$id.desktop"
            fi
            install -m 644 "$temp/$id.desktop" "$desktop"
            printf 'Open Genet from your application menu.\n'
            ;;
        Darwin)
            app="$HOME/Applications/Genet.app"
            contents="$app/Contents"
            mkdir -p "$contents/MacOS" "$contents/Resources"
            install -m 755 "$binary" "$contents/MacOS/genet"
            install -m 644 "$resources/packaging/Info.plist" "$contents/Info.plist"
            plutil -lint "$contents/Info.plist"

            icons="$temp/Genet.iconset"
            mkdir "$icons"
            for size in 16 32 128 256 512; do
                cp "$resources/assets/icons/genet-$size.png" "$icons/icon_${size}x${size}.png"
                double=$((size * 2))
                cp "$resources/assets/icons/genet-$double.png" "$icons/icon_${size}x${size}@2x.png"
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
}

install_genet "$@"
