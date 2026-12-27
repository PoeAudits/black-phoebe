.PHONY: check run

run:
	cargo run --release

# The one way to check this project; it also runs make lint. proptest property
# tests run with a fixed seed and 1000 cases, four times its default.
check:
	cargo fmt --check
	PROPTEST_RNG_SEED=1 PROPTEST_CASES=1000 cargo test

# overlord:begin layout v2
# make check also runs the layout check, ~/.agents/layout/check, unless
# overlord.yaml says layout-check: off. Its exit 2 means no code to check yet.
check: layout
.PHONY: layout
layout:
	@if grep -Eq '^layout-check:[[:space:]]*off([[:space:]]|$$)' overlord.yaml 2>/dev/null; then echo "layout check: off in overlord.yaml"; else $(HOME)/.agents/layout/check . || [ $$? -eq 2 ]; fi
# overlord:end layout

# overlord:begin lint v2
# make lint runs each language's common linter in its standard strict setting,
# wherever the language lives in the project. make check runs it, and so does the CI
# workflow in .github/workflows/lint.yml, so code that passes here passes there.
# go vet and golangci-lint fail on a module with no packages yet, so they run
# only once there are some. A TypeScript folder with a bun lock file is
# installed and linted with bun, any other with pnpm; pnpm keeps to its lock
# file once one exists.
# ast-grep fails on any comment in Go, TypeScript, Rust, Python or Kotlin code,
# except the ones that do work: Go directives and cgo preambles, generated Go
# files, TypeScript reference directives and shebangs. In Go it also fails on an
# else after an if branch that returns, on a variable returned on the line after
# it is assigned, and on a panic outside tests. In tests of every one of these
# languages it fails on a fixed sleep outside a loop. Vendored code is skipped.
# golangci-lint runs only errcheck (fmt.Fprint, Fprintf and Fprintln excepted),
# nilerr, errorlint and depguard on Go. knip fails on unused TypeScript files,
# exports and dependencies, counting bun and node test files as entries; it
# skips prettier, which make check runs, and fast-check, which the starter
# package.json carries for property tests.
# Clippy denies unwrap, expect and #[allow] in Rust; clippy.toml allows unwrap and expect in #[test] functions and #[cfg(test)] code.
# eslint, knip, prettier, ruff and ruff format skip the agent harness folders
# .agents, .claude, .codex and .opencode, which hold skills, not the project's
# code; the other tools do not look in folders whose names start with a dot.
# knip still counts their imports as uses of the project's dependencies.
# Against mocking: depguard bans Go's mock packages, ruff bans unittest.mock,
# and the starter eslint.config.js bans vi.mock, jest.mock and mock.module on
# a relative path.
define LINT_RULES
{id: go-no-comments, language: go, severity: error, message: remove the comment, rule: {kind: comment, not: {any: [{regex: "^//(go:|export |line )"}, {precedes: {kind: import_declaration, regex: "^import \"C\"$$", stopBy: {not: {kind: comment}}}}, {inside: {kind: source_file, stopBy: end, has: {kind: comment, regex: "^// Code generated .* DO NOT EDIT\\.$$"}}}]}}}
---
{id: ts-no-comments, language: typescript, severity: error, message: remove the comment, rule: {kind: comment, not: {regex: "^/// <reference "}}}
---
{id: tsx-no-comments, language: tsx, severity: error, message: remove the comment, rule: {kind: comment, not: {regex: "^/// <reference "}}}
---
{id: rs-no-comments, language: rust, severity: error, message: remove the comment, rule: {any: [{kind: line_comment}, {kind: block_comment}]}}
---
{id: py-no-comments, language: python, severity: error, message: remove the comment, rule: {kind: comment, not: {regex: "^#!"}}}
---
{id: kt-no-comments, language: kotlin, severity: error, message: remove the comment, rule: {any: [{kind: line_comment}, {kind: multiline_comment}]}}
---
{id: go-else-after-return, language: go, severity: error, message: "the if branch returns: drop the else and return early", rule: {kind: if_statement, has: {field: consequence, kind: block, has: {kind: statement_list, has: {kind: return_statement, not: {precedes: {regex: "."}}}}}, all: [{has: {field: alternative, kind: block}}, {not: {inside: {kind: if_statement, field: alternative}}}]}}
---
{id: go-assign-then-return, language: go, severity: error, message: "the value is used once, right here: return the expression", rule: {pattern: return $$X, follows: {pattern: $$X := $$E}}, constraints: {X: {regex: "^[A-Za-z_][A-Za-z0-9_]*$$"}}}
---
{id: go-no-panic, language: go, severity: error, message: "return an error instead of panicking", ignores: ["**/*_test.go"], rule: {kind: call_expression, has: {field: function, regex: "^panic$$"}}}
---
{id: go-test-sleep, language: go, severity: error, message: "a fixed sleep makes the test slow and flaky: wait on a channel or poll the condition in a loop", files: ["**/*_test.go"], rule: {kind: call_expression, has: {field: function, regex: "^time\\.Sleep$$"}, not: {inside: {kind: for_statement, stopBy: {any: [{kind: function_declaration}, {kind: method_declaration}, {kind: func_literal}]}}}}}
---
{id: ts-test-sleep, language: typescript, severity: error, message: "a fixed sleep makes the test slow and flaky: await the event or poll the condition in a loop", files: ["**/*.test.ts", "**/*.spec.ts", "**/*_test.ts", "**/test/**", "**/tests/**", "**/__tests__/**"], rule: {any: [{kind: await_expression, has: {any: [{kind: call_expression, regex: "^(Bun\\.sleep|sleep|delay|setTimeout)\\("}, {kind: new_expression, regex: "^new Promise\\b", has: {stopBy: end, kind: call_expression, regex: "^setTimeout\\("}}]}}, {kind: call_expression, regex: "^Bun\\.sleepSync\\("}], not: {inside: {any: [{kind: for_statement}, {kind: for_in_statement}, {kind: while_statement}, {kind: do_statement}], stopBy: {any: [{kind: function_declaration}, {kind: function_expression}, {kind: arrow_function}, {kind: method_definition}]}}}}}
---
{id: tsx-test-sleep, language: tsx, severity: error, message: "a fixed sleep makes the test slow and flaky: await the event or poll the condition in a loop", files: ["**/*.test.tsx", "**/*.spec.tsx", "**/*_test.tsx", "**/test/**", "**/tests/**", "**/__tests__/**"], rule: {any: [{kind: await_expression, has: {any: [{kind: call_expression, regex: "^(Bun\\.sleep|sleep|delay|setTimeout)\\("}, {kind: new_expression, regex: "^new Promise\\b", has: {stopBy: end, kind: call_expression, regex: "^setTimeout\\("}}]}}, {kind: call_expression, regex: "^Bun\\.sleepSync\\("}], not: {inside: {any: [{kind: for_statement}, {kind: for_in_statement}, {kind: while_statement}, {kind: do_statement}], stopBy: {any: [{kind: function_declaration}, {kind: function_expression}, {kind: arrow_function}, {kind: method_definition}]}}}}}
---
{id: py-test-sleep, language: python, severity: error, message: "a fixed sleep makes the test slow and flaky: wait on the event or poll the condition in a loop", files: ["**/test_*.py", "**/*_test.py", "**/conftest.py", "**/tests/**"], rule: {kind: call, has: {field: function, regex: "^(time\\.|asyncio\\.)?sleep$$"}, not: {any: [{regex: "^asyncio\\.sleep\\(0\\)$$"}, {inside: {any: [{kind: for_statement}, {kind: while_statement}], stopBy: {any: [{kind: function_definition}, {kind: lambda}]}}}]}}}
---
{id: rs-test-sleep, language: rust, severity: error, message: "a fixed sleep makes the test slow and flaky: wait on a channel or poll the condition in a loop", rule: {kind: call_expression, has: {field: function, regex: "(^|::)sleep$$"}, any: [{inside: {kind: function_item, stopBy: end, follows: {kind: attribute_item, regex: "test(\\(.*\\))?\\]$$", stopBy: {not: {kind: attribute_item}}}}}, {inside: {kind: mod_item, stopBy: end, follows: {kind: attribute_item, regex: "^#\\[cfg\\(test\\)\\]$$"}}}], not: {inside: {any: [{kind: for_expression}, {kind: while_expression}, {kind: loop_expression}], stopBy: {any: [{kind: function_item}, {kind: closure_expression}]}}}}}
---
{id: kt-test-sleep, language: kotlin, severity: error, message: "a fixed sleep makes the test slow and flaky: wait on the event or poll the condition in a loop", files: ["**/src/test/**", "**/src/androidTest/**", "**/*Test.kt"], rule: {kind: call_expression, any: [{regex: "^(Thread\\.sleep|SystemClock\\.sleep)\\("}, {regex: "^delay\\(", not: {inside: {kind: call_expression, regex: "^([\\w.]+\\.)?runTest\\b", stopBy: {kind: call_expression, regex: "^withContext\\("}}}}], not: {inside: {any: [{kind: for_statement}, {kind: while_statement}, {kind: do_while_statement}], stopBy: {kind: function_declaration}}}}}
endef
export LINT_RULES
check: lint
.PHONY: lint
lint:
	cd . && cargo clippy --all-targets -- -D warnings -W clippy::cast_possible_truncation -W clippy::cast_sign_loss -W clippy::cast_possible_wrap -D clippy::unwrap_used -D clippy::expect_used -D clippy::allow_attributes
	uvx --from ast-grep-cli==0.51.2 ast-grep scan --inline-rules "$$LINT_RULES" --globs '!**/vendor/**' --report-style short .
# overlord:end lint
