"""Check the exact private Windows runtime on Linux before assembling the lab image."""

from contextlib import contextmanager, ExitStack
from hashlib import sha256
import os
import stat
import sys


# These are measured artifacts. A new build requires independent review and new pins.
FILES = {
    "Qt6Core.dll": (15836710, "a41f3ccbb0d37838d4aec8b1007c26d92d090fb4407230640d2ad66eee1db2a5"),
    "Qt6Gui.dll": (15735836, "96cef5204fda26215688bff92a85b213d824ec653fe9c5e9f4c2685d12e2768d"),
    "Qt6Widgets.dll": (12455496, "f12f46f97c04e312d6b289ab904d1db34706fbcd8964fe620304d5903a4710fe"),
    "iconv.dll": (39877, "b03ea05591c65a83c667709d0432885f4f5b5609e09f627326f0cf7d3808f2f8"),
    "libbz2-1.dll": (116851, "f7d794a895734636f609a93e667bca1f0d363be53fcd5dfe2f6f240847529b3e"),
    "libfreetype-6.dll": (826796, "f6f191498a5c59ecfbba91f859ac4a40545301ac9bba635091ca64d90cb8bc59"),
    "libgcc_s_seh-1.dll": (993597, "45e7411dedbdc7237383e3fcb87a7361e487c8bd69608caeed2a22864286a55d"),
    "libglib-2.0-0.dll": (1713255, "cc9d8a3169c7dd2d6c0dc65595e9149dcd48aa54f0847c27ada4910fd18e8792"),
    "libharfbuzz-0.dll": (1999676, "d00efc0c784cafc45d20fb58f11fd37b277c6f6580b08bc14e841ed934aaa0dd"),
    "libintl-8.dll": (322436, "7b7ee4d1745f637a7444f4064b916e4b2a94ce149a0e7efebe33908a8cac7cfa"),
    "libpcre2-16-0.dll": (668476, "829df46f669fe27095b2e48d7fed153e3e7c5fc44892510c3b409984280c96d7"),
    "libpcre2-8-0.dll": (729314, "b4b3ae12f287b10af683e5e4f5705d4722a4ae36245b55853d46f8d0e4a657a4"),
    "libpng16-16.dll": (281186, "bc1cf849c8c42a101441a6d953c1fac0871180f4be09135c4e4a008f1cd3f7b7"),
    "libstdc++-6.dll": (29628693, "aaba02aa24aeba044f867c1eff82001a3f3861635278ee47e9652d28cef608c9"),
    "libwinpthread-1.dll": (77147, "74ac604e630a01969e35385a7ee569e5a666551c6a3519f84bdbb2dbe41bf3be"),
    "qt.conf": (27, "d23e982f2910242a2bcdf7dabe68b036de9d2bb8ffad64fa9f86020c3ad118a4"),
    "verify-runtime.exe": (161603, "371be05dce80f2ef67e500a99e5d40e3cb2e69571eea139a0ea6c7a08dd95827"),
    "zlib1.dll": (150528, "a95f413059eb603e558d3d02847e7710a330e7b168b21d577437743142090b1f"),
    "platforms": {
        "qwindows.dll": (2920661, "3c08d7a276443f20d79e038cecc5f27d99b357a3dbc086774eb0a80bc9358e4d"),
    },
}


@contextmanager
def opened(name, flags, parent=None):
    fd = os.open(name, flags | os.O_NOFOLLOW, dir_fd=parent)
    try:
        yield fd
    finally:
        os.close(fd)


def identity(info):
    return (info.st_dev, info.st_ino, info.st_mode, info.st_uid, info.st_nlink,
            info.st_size, info.st_mtime_ns, info.st_ctime_ns)


def require(condition):
    if not condition:
        raise ValueError("Unexpected Windows runtime")


def check_file(parent, name, pin, before):
    size, digest = pin
    require(stat.S_ISREG(before.st_mode) and before.st_nlink == 1 and before.st_size == size)
    with opened(name, os.O_RDONLY | os.O_NONBLOCK | os.O_NOCTTY, parent) as fd:
        require(identity(before) == identity(os.fstat(fd)))
        remaining = size
        checksum = sha256()
        while remaining:
            block = os.read(fd, min(remaining, 128 * 1024))
            require(block)
            checksum.update(block)
            remaining -= len(block)
        require(not os.read(fd, 1) and checksum.hexdigest() == digest)
        require(identity(before) == identity(os.fstat(fd)))


def inventory(directory, expected, *, hash_files):
    before = os.fstat(directory)
    require(before.st_uid == os.getuid() and not before.st_mode & 0o7077)
    missing = set(expected)
    # Reject unexpected entries immediately, without collecting unbounded names.
    with os.scandir(directory) as entries:
        for entry in entries:
            require(entry.name in missing)
            missing.remove(entry.name)
    require(not missing)
    result = [identity(before)]
    for name, pin in expected.items():
        info = os.stat(name, dir_fd=directory, follow_symlinks=False)
        require(info.st_uid == os.getuid() and not info.st_mode & 0o7077)
        if isinstance(pin, dict):
            require(stat.S_ISDIR(info.st_mode))
            with opened(name, os.O_DIRECTORY | os.O_RDONLY, directory) as child:
                require(identity(info) == identity(os.fstat(child)))
                result.extend(inventory(child, pin, hash_files=hash_files))
        else:
            if hash_files:
                check_file(directory, name, pin, info)
            result.append(identity(info))
    require(identity(before) == identity(os.fstat(directory)))
    return result


def snapshot(parts, *, hash_files):
    with ExitStack() as stack:
        parent = stack.enter_context(opened("/", os.O_DIRECTORY | os.O_PATH))
        for part in parts[:-1]:
            parent = stack.enter_context(opened(part, os.O_DIRECTORY | os.O_PATH, parent))
        root = stack.enter_context(opened(parts[-1], os.O_DIRECTORY | os.O_RDONLY, parent))
        return inventory(root, FILES, hash_files=hash_files)


def verify(path):
    require(sys.platform == "linux")
    require(path.startswith("/") and len(os.fsencode(path)) < 4096)
    parts = path[1:].split("/")
    require(len(parts) <= 64 and all(part not in ("", ".", "..") for part in parts))
    # Reopen the entire chain to detect replacement during the first pass.
    require(snapshot(parts, hash_files=True) == snapshot(parts, hash_files=False))


if __name__ == "__main__":
    try:
        require(sys.platform == "linux" and sys.flags.isolated and os.getuid() != 0
                and os.getuid() == os.geteuid() and len(sys.argv) == 2)
        verify(sys.argv[1])
    except (OSError, ValueError):
        sys.exit("Windows runtime rejected. Use python3 -BI and a private absolute staging path.")
    print("Windows runtime verified, 17 DLLs, probe and qt.conf.")
