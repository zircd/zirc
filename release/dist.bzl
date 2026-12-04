"""Every platform's release archive from one machine: `:dist`, built for each platform in
bazel/platforms.bzl through a transition, as //release:publish publishes them."""

load("//bazel:platforms.bzl", "PLATFORMS")
load("//bazel:small.bzl", "LTO", "RUSTC_FLAGS", "SMALL")

# The released binaries as small as they go without trading speed (the user's ask, 4 Dec 2026:
# zirc 0.1.83 was 19.5 MB, zircd 19.7 MB, for a client that talks to zircd over a socket):
# small.bzl's SMALL, and no symbol table, 4.5 MB of zirc's. Nothing reads the symbols: no panic
# hook or crash report, and a panic's message names its file and line, which aren't symbols.
# opt-level s is the zirc CLI's alone (//release:zirc_small), not zircd's, which runs for
# days and does the work; panic=abort is nobody's, saving nothing stripped and a task's panic
# would kill zircd. Here, not in --config=release, so the Mac app's release and every other
# build keep theirs.
def _each_platform_impl(_settings, _attr):
    return {
        platform: {
            "//command_line_option:compilation_mode": "opt",
            # As --config=release: releases run on macOS 11 and later.
            "//command_line_option:macos_minimum_os": "11.0",
            "//command_line_option:platforms": str(Label("//bazel/platforms:" + platform)),
            LTO: SMALL[LTO],
            RUSTC_FLAGS: SMALL[RUSTC_FLAGS] + ["-Cstrip=symbols"],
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
        LTO,
        RUSTC_FLAGS,
    ],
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
