PREFIX ?= /usr/local
INSTALL_DIR = $(PREFIX)/bin
LOCAL_DIR = $(HOME)/.local/bin

.PHONY: build release install install-local clean test

build:
	cargo build

release:
	cargo build --release

test:
	cargo test

install: release
	install -d $(INSTALL_DIR)
	install -m 755 target/release/rusticle-tk $(INSTALL_DIR)/rusticle-tk

install-local: release
	install -d $(LOCAL_DIR)
	install -m 755 target/release/rusticle-tk $(LOCAL_DIR)/rusticle-tk

clean:
	cargo clean
