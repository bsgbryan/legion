# SPDX-License-Identifier: MIT OR Apache-2.0
strict := -D warnings -D missing_docs
host := $(strict) -D linker-messages
wasm := wasm32-unknown-unknown
arm := aarch64-unknown-none-softfloat
.PHONY: test test_licensing test_unit test_targets test_conformance test_composition test_discovery test_manifest test_protocol test_authoring test_specialization

test: test_licensing test_unit test_targets test_conformance test_composition test_discovery test_manifest test_protocol test_authoring test_specialization

test_licensing:
	python3 -B tests/audit.py -v

test_unit:
	RUSTFLAGS="$(host)" cargo clippy --locked --all-targets
	RUSTFLAGS="$(host)" cargo test --locked
	RUSTFLAGS="$(host)" cargo run --locked -p legion-composition --example mechanics
	RUSTFLAGS="$(host)" cargo run --locked -p legion-composition --example discovery
	RUSTFLAGS="$(host)" cargo run --locked -p legion-composition --example build_game
	RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps --workspace --exclude legion-cli
	RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps -p legion-cli --target-dir target/cli-doc

test_targets:
	RUSTFLAGS="$(strict)" cargo clippy --locked --release -p bsgbryan-legion --target $(arm) --target $(wasm)
	RUSTFLAGS="$(strict)" cargo build --locked --release -p bsgbryan-legion --target $(arm) --target $(wasm)

test_conformance: test_targets
	rustc --edition=2024 $(host) -O --crate-type rlib --crate-name legion -C panic=abort crates/core/src/lib.rs -o target/liblegion.rlib
	rustc --edition=2024 $(strict) --target $(wasm) -O --crate-type rlib --crate-name legion -C panic=abort crates/core/src/lib.rs -o target/liblegion_wasm.rlib
	rustc --edition=2024 $(host) -O tests/probe.rs --extern legion=target/liblegion.rlib -C panic=abort -o target/probe
	target/probe > target/native.txt
	rustc --edition=2024 $(strict) --target $(wasm) --crate-type cdylib -O -C panic=abort -C strip=symbols tests/probe.rs --extern legion=target/liblegion_wasm.rlib -o target/probe.wasm
	bun tests/compare.ts

test_composition:
	@mkdir -p target
	rustc --edition=2024 $(host) -O --crate-type rlib --crate-name legion_composition crates/composition/src/lib.rs -o target/libcomposition.rlib
	rustc --edition=2024 $(host) -O tests/composition.rs --extern legion_composition=target/libcomposition.rlib -o target/composition
	target/composition > target/composition.txt
	rustc --edition=2024 $(strict) --target $(wasm) -O --crate-type rlib --crate-name legion_composition crates/composition/src/lib.rs -o target/libcomposition_wasm.rlib
	rustc --edition=2024 $(strict) --target $(wasm) --crate-type cdylib -O -C panic=abort -C strip=symbols tests/composition.rs --extern legion_composition=target/libcomposition_wasm.rlib -o target/composition.wasm
	bun tests/composition.ts

test_discovery: test_composition
	rustc --edition=2024 $(host) -O tests/discovery.rs --extern legion_composition=target/libcomposition.rlib -o target/discovery
	target/discovery > target/discovery.txt
	rustc --edition=2024 $(strict) --target $(wasm) --crate-type cdylib -O -C panic=abort -C strip=symbols tests/discovery.rs --extern legion_composition=target/libcomposition_wasm.rlib -o target/discovery.wasm
	bun tests/discovery.ts

test_manifest: test_composition
	rustc --edition=2024 $(host) -O tests/build.rs --extern legion_composition=target/libcomposition.rlib -o target/build_probe
	target/build_probe > target/build.txt
	rustc --edition=2024 $(strict) --target $(wasm) --crate-type cdylib -O -C panic=abort -C strip=symbols tests/build.rs --extern legion_composition=target/libcomposition_wasm.rlib -o target/build.wasm
	bun tests/build.ts

test_protocol:
	RUSTFLAGS="$(host)" cargo build --locked -p legion-cli
	python3 -B tests/authoring.py -v

test_authoring: test_composition
	mkdir -p target/authoring-native target/authoring-wasm
	ln -sf ../libcomposition.rlib target/authoring-native/liblegion_composition.rlib
	ln -sf ../libcomposition_wasm.rlib target/authoring-wasm/liblegion_composition.rlib
	rustc --edition=2024 $(host) -O --crate-type rlib --crate-name legion_authoring crates/authoring/src/lib.rs -L dependency=target/authoring-native --extern legion_composition=target/authoring-native/liblegion_composition.rlib -o target/authoring-native/liblegion_authoring.rlib
	rustc --edition=2024 $(host) -O tests/authoring.rs --extern legion_authoring=target/authoring-native/liblegion_authoring.rlib -L dependency=target/authoring-native -o target/authoring_probe
	target/authoring_probe > target/authoring.txt
	rustc --edition=2024 $(strict) --target $(wasm) -O -C panic=abort --crate-type rlib --crate-name legion_authoring crates/authoring/src/lib.rs --extern legion_composition=target/authoring-wasm/liblegion_composition.rlib -o target/authoring-wasm/liblegion_authoring.rlib
	rustc --edition=2024 $(strict) --target $(wasm) --crate-type cdylib -O -C panic=abort -C strip=symbols tests/authoring.rs --extern legion_authoring=target/authoring-wasm/liblegion_authoring.rlib -L dependency=target/authoring-wasm -o target/authoring.wasm
	bun tests/authoring.ts

test_specialization:
	RUSTFLAGS="$(strict)" cargo clippy --locked --release -p legion-gameplay --target $(arm) --target $(wasm)
	RUSTFLAGS="$(host)" cargo run --locked -p legion-compiler --example specialize
	python3 -B tests/specialization.py
	bun tests/specialization.ts
