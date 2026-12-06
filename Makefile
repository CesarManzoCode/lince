.PHONY: check

# Single check entry point: formatting and tests. Exits 0 before any product exists.
check:
	@if [ -f engines/lince/Cargo.toml ]; then \
		cargo fmt --manifest-path engines/lince/Cargo.toml --check && \
		cargo test --manifest-path engines/lince/Cargo.toml; \
	fi
	@if [ -f tools/tantivy-topk/Cargo.toml ]; then \
		cargo fmt --manifest-path tools/tantivy-topk/Cargo.toml --check && \
		cargo test --manifest-path tools/tantivy-topk/Cargo.toml; \
	fi
	@if [ -d tests ]; then python3 -m unittest discover -s tests -t .; fi
