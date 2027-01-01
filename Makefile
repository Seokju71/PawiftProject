.PHONY: help build release install test examples snake vsix clean

PREFIX ?=
PAWIFT_BIN := ./target/release/pawift

help:
	@echo "Pawift Build Targets:"
	@echo "  make build      - Build debug compiler (target/debug/pawift)"
	@echo "  make release    - Build release compiler (target/release/pawift)"
	@echo "  make install    - Build release and install to ~/.pawift (or PREFIX=<dir>)"
	@echo "  make test       - Run full Rust + FPC test suite (cargo test)"
	@echo "  make examples   - Run all sample examples under examples/"
	@echo "  make snake      - Run the interactive raylib Snake example"
	@echo "  make vsix       - Rebuild VS Code .vsix and TextMate grammar"
	@echo "  make clean      - Remove cargo target/ and example .pawift/ artifacts"

build:
	cargo build

release:
	cargo build --release

install: release
	@if [ -n "$(PREFIX)" ]; then \
		$(PAWIFT_BIN) install --prefix "$(PREFIX)"; \
	else \
		$(PAWIFT_BIN) install; \
	fi

test:
	cargo test

examples: release
	$(PAWIFT_BIN) test \
		examples/ex01_basics_control.sw \
		examples/ex02_struct_generics_ext.sw \
		examples/ex03_interface_dyn_fn.sw \
		examples/ex04_optional_result.sw \
		examples/ex05_realtime_dsp.sw \
		examples/ex06_cold_bridge.sw \
		examples/ex07_multiunit/main.sw \
		examples/ex08_strings.sw \
		examples/ex09_dsp_preset_parser.sw \
		examples/ex10_math_dsp.sw \
		examples/ex11_topaz_features.sw
	rm -rf examples/.pawift examples/ex07_multiunit/.pawift

snake: release
	$(PAWIFT_BIN) run examples/ex12_raylib_snake.sw

vsix:
	python3 -c 'import json, plistlib; g=json.load(open("editors/vscode/syntaxes/pawift.tmLanguage.json")); g.pop("$$schema", None); g["uuid"]="6A3D1C0F-7E2B-4D80-91A4-8B5C0D3E7F00"; plistlib.dump(g, open("editors/textmate/Pawift.tmbundle/Syntaxes/Pawift.tmLanguage","wb"), fmt=plistlib.FMT_XML, sort_keys=False)'
	python3 editors/vscode/build-vsix.py

clean:
	cargo clean
	rm -rf .pawift examples/.pawift examples/ex07_multiunit/.pawift
