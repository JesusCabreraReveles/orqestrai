# OrqestrAI — build reproducible del frontend (Svelte) y del binario (Rust).
# El binario incrusta frontend/dist con rust-embed, así que el frontend se compila primero.

.PHONY: help build frontend backend dev dev-backend dev-frontend test check clean

help: ## Muestra esta ayuda
	@grep -E '^[a-zA-Z_-]+:.*?## ' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-14s\033[0m %s\n", $$1, $$2}'

build: frontend backend ## Compila todo: target/release/orqestrai

frontend: frontend/node_modules ## Compila la UI en frontend/dist
	cd frontend && npm run build

frontend/node_modules: frontend/package-lock.json
	cd frontend && npm ci
	@touch frontend/node_modules

backend: ## Compila el binario release (requiere frontend/dist)
	@test -f frontend/dist/index.html || { echo "Falta frontend/dist: ejecuta 'make frontend' primero"; exit 1; }
	cargo build --release

dev-backend: ## Hub en modo desarrollo en http://127.0.0.1:3000
	@test -f frontend/dist/index.html || $(MAKE) frontend
	cargo run -- serve --port 3000

dev-frontend: frontend/node_modules ## UI con recarga en caliente en http://localhost:5173 (proxy a :3000)
	cd frontend && npm run dev

dev: ## Explica cómo levantar el entorno de desarrollo
	@echo "Abre dos terminales:"
	@echo "  make dev-backend    # API + hub en :3000"
	@echo "  make dev-frontend   # UI con hot reload en :5173"

test: frontend ## Ejecuta los tests de Rust (sin invocar CLIs de agentes reales)
	ORQESTRAI_CLAUDE_BIN=/nonexistent ORQESTRAI_AGY_BIN=/nonexistent cargo test

check: frontend ## Comprobación rápida de compilación (incluye tests)
	cargo check --all-targets

clean: ## Borra artefactos de compilación
	cargo clean
	rm -rf frontend/dist frontend/node_modules
