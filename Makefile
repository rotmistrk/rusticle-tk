# Build output goes outside the checkout: ./target links to it (hooks/build-dir.sh).
BUILD_DIR := $(shell hooks/build-dir.sh)

PREFIX ?= /usr/local
LOCAL_PREFIX ?= $(HOME)/.local
BINARY := target/release/rusticle-tk

# ── IMPORTANT ───────────────────────────────────────────
# NEVER use `cargo install`. It puts binaries in ~/.cargo/bin
# which pollutes PATH precedence. Use `make install-local`
# for user install or `make install` for system-wide.
# ─────────────────────────────────────────────────────────

.PHONY: all build release test install install-local uninstall uninstall-local clean

all: build

build:
	cargo build

release:
	cargo build --release

test:
	cargo test --no-fail-fast

$(BINARY): release

install: $(BINARY)
	install -d $(PREFIX)/bin
	install -m 755 $(BINARY) $(PREFIX)/bin/rusticle-tk
	install -d $(PREFIX)/share/rusticle-tk/examples
	install -m 644 examples/*.tcl $(PREFIX)/share/rusticle-tk/examples/
	@echo "  ✅ rusticle-tk → $(PREFIX)/bin/"

install-local: $(BINARY)
	install -d $(LOCAL_PREFIX)/bin
	install -m 755 $(BINARY) $(LOCAL_PREFIX)/bin/rusticle-tk
	install -d $(LOCAL_PREFIX)/share/rusticle-tk/examples
	install -m 644 examples/*.tcl $(LOCAL_PREFIX)/share/rusticle-tk/examples/
	@echo "  ✅ rusticle-tk → $(LOCAL_PREFIX)/bin/"

uninstall:
	rm -f $(PREFIX)/bin/rusticle-tk
	rm -rf $(PREFIX)/share/rusticle-tk

uninstall-local:
	rm -f $(LOCAL_PREFIX)/bin/rusticle-tk
	rm -rf $(LOCAL_PREFIX)/share/rusticle-tk

clean:
	cargo clean
