#!/bin/sh
# Packages a release: zirc-<version>-<platform>.tar.gz, holding zirc, zirc-remote and the
# licences in a directory of the same name, and its SHA-256 in sha256sum's format.
#
# And zircd: zirc again, a hard link, stored once. zircd was a binary of its own until 0.1.85,
# and the updaters of releases before it (zirc-core's update.rs, and install.sh's) refuse an
# archive without one. Run as zircd, zirc runs zircd, and starts again as `zirc daemon run`
# (crates/zircd/src/foreground.rs), whereupon zircd removes it. Leave it out once no
# release before 0.1.85 is in use.
#
#   package.sh <archive> <checksum> <binary>... -- <licence>...
#
# Bazel runs it for //release:dist; see release/BUILD.bazel.
set -eu

archive="$1"
checksum="$2"
shift 2

name="$(basename "$archive" .tar.gz)"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
mkdir "$stage/$name"
binaries=yes
for file in "$@"; do
    if [ "$file" = -- ]; then
        binaries=no
        continue
    fi
    cp "$file" "$stage/$name/"
    mode=644
    [ "$binaries" = no ] || mode=755
    chmod "$mode" "$stage/$name/$(basename "$file")"
done

[ ! -f "$stage/$name/zirc" ] || ln "$stage/$name/zirc" "$stage/$name/zircd"

# Plain ustar entries, without the files' extended attributes: macOS's bsdtar otherwise
# stores them (com.apple.provenance, quarantine) as pax headers, and GNU tar on Linux warns
# "Ignoring unknown extended header keyword 'LIBARCHIVE.xattr.…'" for each file it unpacks.
# COPYFILE_DISABLE keeps out macOS's ._ AppleDouble files too. package_test.sh checks it.
export COPYFILE_DISABLE=1
set -- --format=ustar
if tar --version 2>/dev/null | grep -q bsdtar; then
    set -- "$@" --no-mac-metadata --no-xattrs --no-acls --no-fflags
fi
# gzip -n leaves the time out of the archive's header.
tar "$@" -cf - -C "$stage" "$name" | gzip -n >"$archive"

if command -v sha256sum >/dev/null 2>&1; then
    hash="$(sha256sum "$archive" | cut -d ' ' -f 1)"
else
    hash="$(shasum -a 256 "$archive" | cut -d ' ' -f 1)"
fi
printf '%s  %s\n' "$hash" "$name.tar.gz" >"$checksum"
