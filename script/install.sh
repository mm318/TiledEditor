#!/usr/bin/env sh
set -eu

# Unpacks the tarball that script/bundle-linux built, at CODECRAFT_BUNDLE_PATH, into ~/.local/.
# To build and install in one go, run script/install-linux.

main() {
    channel="${CODECRAFT_CHANNEL:-stable}"

    if [ "$(uname -s)" != "Linux" ]; then
        echo "Unsupported platform $(uname -s)"
        exit 1
    fi

    if [ ! -f "${CODECRAFT_BUNDLE_PATH:-}" ]; then
        echo "Set CODECRAFT_BUNDLE_PATH to a tarball built by script/bundle-linux, or run script/install-linux"
        exit 1
    fi

    install_bundle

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

install_bundle() {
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
    tar -xzf "$CODECRAFT_BUNDLE_PATH" -C "$HOME/.local/"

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
    ln -sf "$HOME/.local/codecraft$suffix.app/bin/codecraft" "$HOME/.local/bin/codecraft"

    # Copy .desktop file
    desktop_file_path="$HOME/.local/share/applications/${appid}.desktop"
    src_dir="$HOME/.local/codecraft$suffix.app/share/applications"
    cp "$src_dir/${appid}.desktop" "${desktop_file_path}"
    sed -i "s|Icon=codecraft|Icon=$HOME/.local/codecraft$suffix.app/share/icons/hicolor/512x512/apps/codecraft.png|g" "${desktop_file_path}"
    sed -i "s|Exec=codecraft|Exec=$HOME/.local/codecraft$suffix.app/bin/codecraft|g" "${desktop_file_path}"
}

main "$@"
