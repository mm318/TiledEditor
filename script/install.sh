#!/usr/bin/env sh
set -eu

# Downloads a tarball from https://zed.dev/releases and unpacks it
# into ~/.local/. If you'd prefer to do this manually, instructions are at
# https://zed.dev/docs/linux.

main() {
    platform="$(uname -s)"
    arch="$(uname -m)"
    channel="${CODECRAFT_CHANNEL:-stable}"
    CODECRAFT_VERSION="${CODECRAFT_VERSION:-latest}"
    # Use TMPDIR if available (for environments with non-standard temp directories)
    if [ -n "${TMPDIR:-}" ] && [ -d "${TMPDIR}" ]; then
        temp="$(mktemp -d "$TMPDIR/codecraft-XXXXXX")"
    else
        temp="$(mktemp -d "/tmp/codecraft-XXXXXX")"
    fi

    if [ "$platform" = "Darwin" ]; then
        platform="macos"
    elif [ "$platform" = "Linux" ]; then
        platform="linux"
    else
        echo "Unsupported platform $platform"
        exit 1
    fi

    case "$platform-$arch" in
        macos-arm64* | linux-arm64* | linux-aarch64)
            arch="aarch64"
            ;;
        macos-x86* | linux-x86*)
            arch="x86_64"
            ;;
        *)
            echo "Unsupported platform or architecture"
            exit 1
            ;;
    esac

    if command -v curl >/dev/null 2>&1; then
        curl () {
            command curl -fL "$@"
        }
    elif command -v wget >/dev/null 2>&1; then
        curl () {
            wget -O- "$@"
        }
    else
        echo "Could not find 'curl' or 'wget' in your path"
        exit 1
    fi

    "$platform" "$@"

    if [ "$(command -v codecraft)" = "$HOME/.local/bin/codecraft" ]; then
        echo "CodeCraft has been installed. Run with 'codecraft'"
    else
        echo "To run CodeCraft from your terminal, you must add ~/.local/bin to your PATH"
        echo "Run:"

        case "$SHELL" in
            *zsh)
                echo "   echo 'export PATH=\$HOME/.local/bin:\$PATH' >> ~/.zshrc"
                echo "   source ~/.zshrc"
                ;;
            *fish)
                echo "   fish_add_path -U $HOME/.local/bin"
                ;;
            *)
                echo "   echo 'export PATH=\$HOME/.local/bin:\$PATH' >> ~/.bashrc"
                echo "   source ~/.bashrc"
                ;;
        esac

        echo "To run CodeCraft now, '~/.local/bin/codecraft'"
    fi
}

linux() {
    if [ -n "${CODECRAFT_BUNDLE_PATH:-}" ]; then
        cp "$CODECRAFT_BUNDLE_PATH" "$temp/codecraft-linux-$arch.tar.gz"
    else
        echo "Downloading CodeCraft version: $CODECRAFT_VERSION"
        curl "https://cloud.zed.dev/releases/$channel/$ZED_VERSION/download?asset=zed&arch=$arch&os=linux&source=install.sh" > "$temp/codecraft-linux-$arch.tar.gz"
    fi

    suffix=""
    if [ "$channel" != "stable" ]; then
        suffix="-$channel"
    fi

    appid=""
    case "$channel" in
      stable)
        appid="dev.codecraft.CodeCraft"
        ;;
      nightly)
        appid="dev.codecraft.CodeCraft-Nightly"
        ;;
      preview)
        appid="dev.codecraft.CodeCraft-Preview"
        ;;
      dev)
        appid="dev.codecraft.CodeCraft-Dev"
        ;;
      *)
        echo "Unknown release channel: ${channel}. Using stable app ID."
        appid="dev.codecraft.CodeCraft"
        ;;
    esac

    # Unpack
    rm -rf "$HOME/.local/codecraft$suffix.app"
    mkdir -p "$HOME/.local/codecraft$suffix.app"
    tar -xzf "$temp/codecraft-linux-$arch.tar.gz" -C "$HOME/.local/"

    codecraft_editor="$HOME/.local/codecraft$suffix.app/libexec/codecraft-editor"
    if [ -f "$codecraft_editor" ] && command -v ldd >/dev/null 2>&1; then
        missing="$(ldd "$codecraft_editor" 2>/dev/null | sed -n 's/^[[:space:]]*\(.*\) => not found$/\1/p')"
        if [ -n "$missing" ]; then
            echo "Warning: your system is missing libraries that CodeCraft needs:"
            echo "$missing" | sed 's/^/    /'
            echo "Install them with your package manager, or CodeCraft will fail to start."
        fi
    fi

    # Setup ~/.local directories
    mkdir -p "$HOME/.local/bin" "$HOME/.local/share/applications"

    # Link the binary
    if [ -f "$HOME/.local/codecraft$suffix.app/bin/codecraft" ]; then
        ln -sf "$HOME/.local/codecraft$suffix.app/bin/codecraft" "$HOME/.local/bin/codecraft"
    else
        # support for versions before 0.139.x.
        ln -sf "$HOME/.local/codecraft$suffix.app/bin/cli" "$HOME/.local/bin/codecraft"
    fi

    # Copy .desktop file
    desktop_file_path="$HOME/.local/share/applications/${appid}.desktop"
    src_dir="$HOME/.local/codecraft$suffix.app/share/applications"
    if [ -f "$src_dir/${appid}.desktop" ]; then
        cp "$src_dir/${appid}.desktop" "${desktop_file_path}"
    else
        # Fallback for older tarballs
        cp "$src_dir/codecraft$suffix.desktop" "${desktop_file_path}"
    fi
    sed -i "s|Icon=codecraft|Icon=$HOME/.local/codecraft$suffix.app/share/icons/hicolor/512x512/apps/codecraft.png|g" "${desktop_file_path}"
    sed -i "s|Exec=codecraft|Exec=$HOME/.local/codecraft$suffix.app/bin/codecraft|g" "${desktop_file_path}"
}

macos() {
    echo "Downloading CodeCraft version: $CODECRAFT_VERSION"
    curl "https://cloud.zed.dev/releases/$channel/$ZED_VERSION/download?asset=zed&os=macos&arch=$arch&source=install.sh" > "$temp/CodeCraft-$arch.dmg"
    hdiutil attach -quiet "$temp/CodeCraft-$arch.dmg" -mountpoint "$temp/mount"
    app="$(cd "$temp/mount/"; echo *.app)"
    echo "Installing $app"
    if [ -d "/Applications/$app" ]; then
        echo "Removing existing $app"
        rm -rf "/Applications/$app"
    fi
    ditto "$temp/mount/$app" "/Applications/$app"
    hdiutil detach -quiet "$temp/mount"

    mkdir -p "$HOME/.local/bin"
    # Link the binary
    ln -sf "/Applications/$app/Contents/MacOS/cli" "$HOME/.local/bin/codecraft"
}

main "$@"
