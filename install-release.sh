#!/bin/sh
set -eu

# The Linux archive is built on Ubuntu 22.04, so it needs glibc 2.35 or newer.
# Compare the running glibc against that floor before downloading it.
glibc_version() {
    have=$(getconf GNU_LIBC_VERSION 2>/dev/null | awk '{print $2}') || have=
    if [ -z "$have" ]; then
        have=$(ldd --version 2>/dev/null | head -n 1 | awk '{print $NF}') || have=
    fi
    printf '%s' "$have"
}

glibc_at_least() {
    have=$(glibc_version)
    case "$have" in
        [0-9]*.[0-9]*) ;;
        *) return 0 ;;  # Unknown: let the prebuilt archive try.
    esac
    awk -v have="$have" -v need="$1" 'BEGIN {
        split(have, h, "."); split(need, n, ".")
        for (i = 1; i <= 2; i++) {
            if (h[i] + 0 > n[i] + 0) exit 0
            if (h[i] + 0 < n[i] + 0) exit 1
        }
        exit 0
    }'
}

# Used when the prebuilt Linux binary cannot run on this glibc.
build_from_source() {
    printf 'This machine has glibc %s. The prebuilt Linux archive is built on Ubuntu 22.04 and needs glibc 2.35, so it will not run here.\n' "$(glibc_version)"
    if command -v cargo >/dev/null 2>&1 && command -v git >/dev/null 2>&1; then
        printf 'Building Genet from source instead. This takes a few minutes.\n'
        git clone --depth 1 https://github.com/partg952/Genet-Docker-Client.git "$temp/src"
        ( cd "$temp/src" && cargo build --release --locked )
        binary="$temp/src/target/release/docker-client"
        resources="$temp/src"
        return 0
    fi
    printf 'Install a Rust toolchain from https://rustup.rs, then run:\n' >&2
    printf '  git clone https://github.com/partg952/Genet-Docker-Client.git\n' >&2
    printf '  cd Genet-Docker-Client && ./install.sh\n' >&2
    exit 1
}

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
        binary=
        case "$os:$arch" in
            Linux:x86_64)
                platform=linux-x86_64
                if ! glibc_at_least 2.35; then
                    build_from_source
                fi
                ;;
            Darwin:arm64) platform=macos-arm64 ;;
            Darwin:x86_64) platform=macos-x86_64 ;;
            *)
                printf 'No Genet release for %s (%s).\n' "$os" "$arch" >&2
                exit 1
                ;;
        esac

        if [ -z "$binary" ]; then

            version=v0.1.1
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
    fi

    bin_dir="$HOME/.local/bin"
    command_path="$bin_dir/genet"
    mkdir -p "$bin_dir"
    if [ -d "$command_path" ]; then
        printf 'Cannot install the terminal command because %s is a directory.\n' "$command_path" >&2
        exit 1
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
            ln -s "$app/genet" "$temp/launcher"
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
            cat > "$temp/launcher" <<'LAUNCHER'
#!/bin/sh
exec open "$HOME/Applications/Genet.app"
LAUNCHER
            chmod 755 "$temp/launcher"
            printf 'Open %s in Finder.\n' "$app"
            ;;
        *)
            printf 'Genet supports Linux and macOS.\n' >&2
            exit 1
            ;;
    esac

    # Earlier releases installed a standalone binary at this path.
    if [ -L "$command_path" ] || [ -f "$command_path" ]; then
        if [ -L "$command_path" ] && [ -L "$temp/launcher" ] &&
            [ "$(readlink "$command_path")" = "$(readlink "$temp/launcher")" ]; then
            rm "$command_path"
        elif [ ! -L "$command_path" ] && [ ! -L "$temp/launcher" ] &&
            cmp -s "$command_path" "$temp/launcher"; then
            rm "$command_path"
        else
            backup=$(mktemp "$bin_dir/genet.backup.XXXXXX")
            mv -f "$command_path" "$backup"
            printf 'Saved the previous terminal command at %s\n' "$backup"
        fi
    fi
    mv "$temp/launcher" "$command_path"
    if [ "$(command -v genet || true)" = "$command_path" ]; then
        printf 'From a terminal, run: genet\n'
    else
        printf '%s\n' 'From a terminal, run: ~/.local/bin/genet'
        printf "%s\n" "To use the short command in this shell, run: export PATH=\"\$HOME/.local/bin:\$PATH\""
    fi
}

install_genet "$@"
