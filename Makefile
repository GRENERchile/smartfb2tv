export CMAKE_POLICY_VERSION_MINIMUM := 3.5
export WHISPER_DONT_GENERATE_BINDINGS := 1
SHELL := /bin/bash
export PATH := $(HOME)/.cargo/bin:$(PATH)

.PHONY: help setup-linux run linux deb appimage rpm clean

help:
	@echo "Comandos SmartFB2TV (Linux Multi-distro):"
	@echo "  make setup-linux  -> Instala dependencias, Rust y Tauri CLI (1 sola vez)"
	@echo "  make run          -> Abre SmartFB2TV ahora mismo para probar y depurar"
	@echo "  make linux        -> Compila .deb + .AppImage universal en ./dist/"
	@echo "  make rpm          -> Compila tambien .rpm (requiere paquete rpm)"

setup-linux:
	sudo apt-get update
	sudo apt-get install -y build-essential curl wget file cmake clang libclang-dev pkg-config \
		libwebkit2gtk-4.1-dev libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev \
		gstreamer1.0-libav gstreamer1.0-plugins-good gstreamer1.0-plugins-bad ffmpeg \
		libfuse2t64 || sudo apt-get install -y libfuse2 || true
	@if ! command -v cargo >/dev/null 2>&1; then \
		curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y; \
	fi
	source "$$HOME/.cargo/env" && cargo install tauri-cli --version "^2.0" --locked

run:
	cd src-tauri && cargo tauri dev --features local-whisper

linux:
	cd src-tauri && NO_STRIP=1 cargo tauri build --bundles deb,appimage --features local-whisper
	cp -f src-tauri/target/release/bundle/deb/*1.2.0*.deb dist/smartfb2tv-linux-amd64.deb
	cp src-tauri/target/release/bundle/appimage/*.AppImage dist/SmartFB2TV-x86_64.AppImage
	chmod +x dist/SmartFB2TV-x86_64.AppImage
	@echo ""
	@echo ">>> LISTO EN ./dist/:"
	@ls -lh dist/

deb:
	cd src-tauri && cargo tauri build --bundles deb --features local-whisper
	cp -f src-tauri/target/release/bundle/deb/*1.2.0*.deb dist/smartfb2tv-linux-amd64.deb

appimage:
	cd src-tauri && NO_STRIP=1 cargo tauri build --bundles appimage --features local-whisper
	cp src-tauri/target/release/bundle/appimage/*.AppImage dist/SmartFB2TV-x86_64.AppImage
	chmod +x dist/SmartFB2TV-x86_64.AppImage

rpm:
	cd src-tauri && cargo tauri build --bundles rpm --features local-whisper
	cp src-tauri/target/release/bundle/rpm/*.rpm dist/smartfb2tv-linux-x86_64.rpm

clean:
	cd src-tauri && cargo clean
