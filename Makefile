CARGO ?= cargo
FOLDER ?= data/emendas
CONFIG ?=
DATA_DIR ?= fiodameada-db
CASE ?= DEFAULT_CASE
TIMEOUT ?= 60

.PHONY: help build check test fmt clippy clean run run-no-tui explore web-install web-dev web-build server server-api desktop-sidecar desktop-dev desktop-build docker-up docker-down
.DEFAULT_GOAL := help

help: ## Show available targets and variables
	@echo "Fio da Meada — development targets"
	@echo ""
	@grep -E '^[a-zA-Z0-9_-]+:.*##' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*## "}; {printf "  %-14s %s\n", $$1, $$2}'
	@echo ""
	@echo "Variables:"
	@echo "  FOLDER=$(FOLDER)"
	@echo "  CONFIG=$(CONFIG)"
	@echo "  DATA_DIR=$(DATA_DIR)"
	@echo "  CASE=$(CASE)"
	@echo "  TIMEOUT=$(TIMEOUT)"

build: web-build ## Build the workspace
	$(CARGO) build --workspace

check: web-build ## Fast compile check without binaries
	$(CARGO) check --workspace

test: ## Run all workspace tests
	$(CARGO) test --workspace

fmt: ## Format Rust code
	$(CARGO) fmt --all

clippy: ## Run clippy with warnings denied
	$(CARGO) clippy --workspace --all-targets -- -D warnings

clean: ## Remove build artifacts and local data directories
	$(CARGO) clean
	rm -rf "$(DATA_DIR)" db fiodameada-db

run: web-build ## Run the loader pipeline with TUI and web UI
ifdef CONFIG
	$(CARGO) run -p meada-cli -- run \
		--config "$(CONFIG)" \
		--data-dir "$(DATA_DIR)" \
		--timeout "$(TIMEOUT)"
else
	$(CARGO) run -p meada-cli -- run \
		--folder "$(FOLDER)" \
		--data-dir "$(DATA_DIR)" \
		--case-name "$(CASE)" \
		--timeout "$(TIMEOUT)"
endif

run-no-tui: ## Run the loader pipeline without TUI
ifdef CONFIG
	$(CARGO) run -p meada-cli -- run \
		--config "$(CONFIG)" \
		--data-dir "$(DATA_DIR)" \
		--timeout "$(TIMEOUT)" \
		--no-tui
else
	$(CARGO) run -p meada-cli -- run \
		--folder "$(FOLDER)" \
		--data-dir "$(DATA_DIR)" \
		--case-name "$(CASE)" \
		--timeout "$(TIMEOUT)" \
		--no-tui
endif

explore: web-build ## Browse persisted pipeline data (TUI + web UI by default)
	$(CARGO) run -p meada-cli -- explore --data-dir "$(DATA_DIR)"

web-install: ## Install web UI dependencies (requires Node 20+)
	cd web && npm install

web-dev: ## Start Vite dev server (proxies /api to meada-server)
	cd web && npm run dev

web-build: ## Build web UI to web/dist
	cd web && npm run build

server: web-build ## Run meada-server with embedded UI
	$(CARGO) run -p meada-server -- --data-dir "$(DATA_DIR)"

server-api: ## Run meada-server API only (for web-dev or desktop)
	$(CARGO) run -p meada-server -- --api-only --data-dir "$(DATA_DIR)"

desktop-sidecar: ## Build meada-server sidecar for Tauri bundle
	apps/meada-desktop/scripts/copy-sidecar.sh

desktop-dev: desktop-sidecar ## Run Tauri desktop in dev mode
	cd apps/meada-desktop && npm install && npm run dev

desktop-build: web-build ## Build Tauri desktop app bundle (release sidecar)
	RELEASE=1 apps/meada-desktop/scripts/copy-sidecar.sh
	cd apps/meada-desktop && npm install && npm run build

docker-up: ## Start SurrealDB, Surrealist and Iggy (docker compose)
	docker compose up -d

docker-down: ## Stop Docker Compose dependencies
	docker compose down
