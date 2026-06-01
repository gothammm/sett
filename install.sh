#!/usr/bin/env bash
set -euo pipefail

# Sett - AI Coding Agent Installer
# Usage: curl -fsSL https://raw.githubusercontent.com/gothammm/sett/main/install.sh | sh

REPO="gothammm/sett"
INSTALL_DIR="${HOME}/.local/bin"
BINARY_NAME="sett"
VERSION="${1:-latest}"

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

info() {
    echo -e "${GREEN}[info]${NC} $1"
}

warn() {
    echo -e "${YELLOW}[warn]${NC} $1"
}

error() {
    echo -e "${RED}[error]${NC} $1"
    exit 1
}

# Detect OS and architecture
detect_platform() {
    local os arch

    os=$(uname -s | tr '[:upper:]' '[:lower:]')
    arch=$(uname -m)

    case "$os" in
        linux*)
            OS="linux"
            ;;
        darwin*)
            OS="macos"
            ;;
        *)
            error "Unsupported operating system: $os"
            ;;
    esac

    case "$arch" in
        x86_64|amd64)
            ARCH="x86_64"
            ;;
        aarch64|arm64)
            ARCH="arm64"
            ;;
        *)
            error "Unsupported architecture: $arch"
            ;;
    esac

    info "Detected platform: ${OS}-${ARCH}"
}

# Get the latest release version from GitHub
get_latest_version() {
    local api_url="https://api.github.com/repos/${REPO}/releases/latest"
    local version

    if command -v curl >/dev/null 2>&1; then
        version=$(curl -s "$api_url" | grep '"tag_name"' | cut -d '"' -f 4)
    elif command -v wget >/dev/null 2>&1; then
        version=$(wget -qO- "$api_url" | grep '"tag_name"' | cut -d '"' -f 4)
    else
        error "curl or wget is required for installation"
    fi

    if [ -z "$version" ]; then
        error "Failed to fetch latest version"
    fi

    echo "$version"
}

# Download and install the binary
install_binary() {
    local version="$1"
    local asset_name="sett-${OS}-${ARCH}.tar.gz"
    local download_url="https://github.com/${REPO}/releases/download/${version}/${asset_name}"
    local tmp_dir

    info "Downloading Sett ${version}..."
    
    tmp_dir=$(mktemp -d)
    trap "rm -rf $tmp_dir" EXIT

    if command -v curl >/dev/null 2>&1; then
        curl -L "$download_url" -o "${tmp_dir}/${asset_name}"
    elif command -v wget >/dev/null 2>&1; then
        wget "$download_url" -O "${tmp_dir}/${asset_name}"
    fi

    info "Extracting..."
    tar -xzf "${tmp_dir}/${asset_name}" -C "$tmp_dir"

    # Create install directory if it doesn't exist
    mkdir -p "$INSTALL_DIR"

    # Move binary to install directory
    local extracted_binary
    extracted_binary=$(find "$tmp_dir" -name "$BINARY_NAME" -type f | head -n 1)
    
    if [ -z "$extracted_binary" ]; then
        error "Failed to find binary in archive"
    fi

    mv "$extracted_binary" "${INSTALL_DIR}/${BINARY_NAME}"
    chmod +x "${INSTALL_DIR}/${BINARY_NAME}"

    info "Sett installed to ${INSTALL_DIR}/${BINARY_NAME}"
}

# Check if install directory is in PATH
check_path() {
    if [[ ":$PATH:" != *":$INSTALL_DIR:"* ]]; then
        warn "${INSTALL_DIR} is not in your PATH"
        echo ""
        echo "Add it to your shell profile by adding this line:"
        echo ""
        case "$SHELL" in
            */zsh)
                echo "  echo 'export PATH=\"\$HOME/.local/bin:\$PATH\"' >> ~/.zshrc"
                echo "  source ~/.zshrc"
                ;;
            */bash)
                echo "  echo 'export PATH=\"\$HOME/.local/bin:\$PATH\"' >> ~/.bashrc"
                echo "  source ~/.bashrc"
                ;;
            *)
                echo "  export PATH=\"\$HOME/.local/bin:\$PATH\""
                ;;
        esac
        echo ""
    fi
}

# Verify installation
verify_installation() {
    if command -v "$BINARY_NAME" >/dev/null 2>&1; then
        info "Installation successful!"
        echo ""
        echo "Run 'sett --help' to get started"
        echo "Set OPENROUTER_API_KEY environment variable before running"
    else
        check_path
        echo ""
        echo "Run the following to start using Sett:"
        echo "  ${INSTALL_DIR}/${BINARY_NAME} --help"
    fi
}

# Build from source as fallback
build_from_source() {
    info "Pre-built binary not available, building from source..."
    
    if ! command -v cargo >/dev/null 2>&1; then
        error "Rust toolchain is required for building from source. Install rustup: https://rustup.rs/"
    fi
    
    local tmp_dir
    tmp_dir=$(mktemp -d)
    trap "rm -rf $tmp_dir" EXIT
    
    info "Cloning repository..."
    git clone "https://github.com/${REPO}.git" "$tmp_dir"
    cd "$tmp_dir"
    
    info "Building..."
    cargo build --release
    
    mkdir -p "$INSTALL_DIR"
    cp "target/release/${BINARY_NAME}" "${INSTALL_DIR}/${BINARY_NAME}"
    chmod +x "${INSTALL_DIR}/${BINARY_NAME}"
    
    info "Sett installed to ${INSTALL_DIR}/${BINARY_NAME}"
}

main() {
    echo ""
    echo "  Sett - AI Coding Agent Installer"
    echo "  ================================"
    echo ""

    detect_platform

    # Get version
    if [ "$VERSION" = "latest" ]; then
        VERSION=$(get_latest_version)
        info "Latest version: ${VERSION}"
    fi

    # Try to download, fallback to source build
    if install_binary "$VERSION"; then
        verify_installation
    else
        warn "Failed to download pre-built binary"
        build_from_source
        verify_installation
    fi
}

main
