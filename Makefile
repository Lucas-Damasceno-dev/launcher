.PHONY: help install dev build test check clean

help: ## Lista os comandos disponíveis
	@grep -E '^[a-zA-Z_-]+:.*?## .*$$' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "\033[36m%-10s\033[0m %s\n", $$1, $$2}'

install: ## Instala dependências npm
	npm install

dev: ## Frontend em modo dev (sem Tauri)
	npm run dev

desktop: ## App completo em modo dev (Tauri + Vite)
	npm run desktop

build: ## Build frontend produção (tsc + vite)
	npm run build

bundle: ## Build desktop produção (instalador)
	npm run build:desktop

test: ## Testes frontend (vitest)
	npx vitest run

check: ## Checagem Rust (cargo check + testes)
	cd src-tauri && cargo check && cargo test

clean: ## Limpa artefatos
	rm -rf dist src-tauri/target src-tauri/gen/schemas
