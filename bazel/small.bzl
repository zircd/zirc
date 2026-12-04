"""Rust as it ships, as small as it goes without trading speed: the zirc release's binaries
(//release:dist.bzl) and the phones' core (//oss/apps/mobile/core), said once."""

load("@rules_cc//cc/common:cc_info.bzl", "CcInfo")

LTO = str(Label("@rules_rust//rust/settings:lto"))
RUSTC_FLAGS = str(Label("@rules_rust//rust/settings:extra_rustc_flags"))

# Fat LTO across every crate, and one codegen unit (4 Dec 2026): zirc 19.5 to 9.9 MB on arm64
# macOS with its symbols stripped (fat LTO alone 13.1); the phones' core, Android's arm64
# libzirc_mobile.so stripped as Play gets it 20.5 to 15.4 MB (fat LTO alone 16.4), iOS's
# ZircCore 18.2 to 14.0. opt-level s would make the core 12.2 MB, z 11.0, but its work a
# quarter slower with s, twice to three times with z (zirc-chat's perf tests: a phone's refresh
# 24, 29 and 65 ms on an M-series Mac), so only the zirc CLI has it. Settings of rules_rust's,
# for every crate a target is built from, so set by a transition (`small` below, and
# dist.bzl's), not on the command line: every other build, and a test's, keeps its own.
SMALL = {
    LTO: "fat",
    RUSTC_FLAGS: ["-Ccodegen-units=1"],
}

def _small_impl(settings, attr):
    # An enum, not a string: compared as one, every build is unoptimised.
    if str(settings["//command_line_option:compilation_mode"]) != "opt":
        return {LTO: settings[LTO], RUSTC_FLAGS: settings[RUSTC_FLAGS]}
    wanted = SMALL[RUSTC_FLAGS] + (["-Copt-level=" + attr.opt_level] if attr.opt_level else [])
    flags = settings[RUSTC_FLAGS]
    return {LTO: SMALL[LTO], RUSTC_FLAGS: flags + [flag for flag in wanted if flag not in flags]}

_small = transition(
    implementation = _small_impl,
    inputs = ["//command_line_option:compilation_mode", LTO, RUSTC_FLAGS],
    outputs = [LTO, RUSTC_FLAGS],
)

def _small_rule_impl(ctx):
    target = ctx.attr.target[0]
    # A binary as itself alone, for $(execpath); a library with what C links it by.
    executable = target[DefaultInfo].files_to_run.executable
    files = depset([executable]) if executable else target[DefaultInfo].files
    providers = [DefaultInfo(files = files)]
    return providers + [target[CcInfo]] if CcInfo in target else providers

small = rule(
    implementation = _small_rule_impl,
    doc = """`target`, a Rust binary or library, built SMALL in an optimised build (-c opt) and
    as it is in any other; with `opt_level` (s or z), every crate of it optimised for size.""",
    attrs = {
        "opt_level": attr.string(values = ["", "s", "z"]),
        "target": attr.label(cfg = _small, mandatory = True),
        "_allowlist_function_transition": attr.label(
            default = "@bazel_tools//tools/allowlists/function_transition_allowlist",
        ),
    },
)
