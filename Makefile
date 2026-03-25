.PHONY: build-worker serve build clean e2e e2e-install

WASM_BINDGEN := $(HOME)/Library/Caches/.wasm-pack/wasm-bindgen-cargo-install-0.2.114/wasm-bindgen

build-worker:
	mkdir -p static/pkg
	cargo build -p worker --target wasm32-unknown-unknown --release
	$(WASM_BINDGEN) target/wasm32-unknown-unknown/release/worker.wasm --out-dir static/pkg --target web --no-typescript

serve: build-worker
	trunk serve

build: build-worker
	trunk build --release

clean:
	cargo clean
	rm -rf dist static/pkg

e2e-install:
	npm install
	npx playwright install chromium

e2e:
	npm run test:e2e
