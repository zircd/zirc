"""Every platform's release archive from one machine: `:dist`, built for each platform in
bazel/platforms.bzl through a transition, as //release:publish publishes them."""

load("//bazel:platforms.bzl", "PLATFORMS")

# The released binaries as small as they go without trading speed (the user's ask, 4 Dec 2026:
# zirc 0.1.83 was 19.5 MB, zircd 19.7 MB, for a client that talks to zircd over a socket). Fat
# LTO across every crate, one codegen unit, and no symbol table: zirc 19.5 to 9.9 MB on arm64
# macOS (fat LTO alone 13.1, thin 19.9, the symbols 4.5). Nothing reads the symbols: no panic
# hook or crash report, and a panic's message names its file and line, which aren't symbols.
# opt-level s is the zirc CLI's alone (for_size, below), not zircd's, which runs for days and
# does the work; panic=abort is nobody's, saving nothing stripped and a task's panic would kill
# zircd. Here, not in --config=release, so the Mac app's release and every other build keep
# theirs.
_LTO = str(Label("@rules_rust//rust/settings:lto"))
_RUSTC_FLAGS = str(Label("@rules_rust//rust/settings:extra_rustc_flags"))

def _each_platform_impl(_settings, _attr):
    return {
        platform: {
            "//command_line_option:compilation_mode": "opt",
            # As --config=release: releases run on macOS 11 and later.
            "//command_line_option:macos_minimum_os": "11.0",
            "//command_line_option:platforms": str(Label("//bazel/platforms:" + platform)),
            _LTO: "fat",
            _RUSTC_FLAGS: ["-Ccodegen-units=1", "-Cstrip=symbols"],
        }
        for platform in PLATFORMS
    }

_each_platform = transition(
    implementation = _each_platform_impl,
    inputs = [],
    outputs = [
        "//command_line_option:compilation_mode",
        "//command_line_option:macos_minimum_os",
        "//command_line_option:platforms",
        _LTO,
        _RUSTC_FLAGS,
    ],
)

def _for_size_impl(settings, _attr):
    flags = settings[_RUSTC_FLAGS]
    return {_RUSTC_FLAGS: flags if "-Copt-level=s" in flags else flags + ["-Copt-level=s"]}

# The zirc CLI optimised for size, not speed (the user's choice, 4 Dec 2026): a short-lived
# client of zircd's socket, 9.9 to about 7.9 MB on arm64 macOS. Every crate it's built from in
# a configuration of its own: the binary's flag alone gave 9.0 MB, its libraries already
# optimised for speed, and they're zircd's too, which stays as it is.
_for_size = transition(
    implementation = _for_size_impl,
    inputs = [_RUSTC_FLAGS],
    outputs = [_RUSTC_FLAGS],
)

def _for_size_rule_impl(ctx):
    binary = ctx.attr.binary[0][DefaultInfo].files_to_run.executable
    out = ctx.actions.declare_file(ctx.label.name + "/" + binary.basename)
    ctx.actions.symlink(output = out, target_file = binary, is_executable = True)
    return [DefaultInfo(files = depset([out]), executable = out)]

for_size = rule(
    implementation = _for_size_rule_impl,
    doc = "`binary`, every crate of it optimised for size (-Copt-level=s), named as it is.",
    executable = True,
    attrs = {
        "binary": attr.label(cfg = _for_size, mandatory = True, executable = True),
        "_allowlist_function_transition": attr.label(
            default = "@bazel_tools//tools/allowlists/function_transition_allowlist",
        ),
    },
)

def _every_platform_impl(ctx):
    files = depset(transitive = [dist[DefaultInfo].files for dist in ctx.attr.dist])
    return [DefaultInfo(files = files, runfiles = ctx.runfiles(transitive_files = files))]

every_platform = rule(
    implementation = _every_platform_impl,
    doc = "`dist`, the archive and checksum for the machine building it, for every platform.",
    attrs = {
        "dist": attr.label(cfg = _each_platform, mandatory = True),
        "_allowlist_function_transition": attr.label(
            default = "@bazel_tools//tools/allowlists/function_transition_allowlist",
        ),
    },
)
