"""Windows compatibility shims for POSIX-only file calls (dev on Windows).

The office keeps its secret files private with POSIX ownership and modes
(os.fchown/os.fchmod/os.chown), which do not exist on Windows. On Windows this
module fills the missing os.* calls with best-effort no-ops so the server can
run for development; production (Docker/Linux) uses the real calls and gains
the actual protection. Import this once, early, before those calls run.
"""
import os

if os.name == "nt":
    if not hasattr(os, "fchmod"):
        def _fchmod(fd, mode):  # noqa: ANN001 - POSIX signature
            return None

        os.fchmod = _fchmod
    if not hasattr(os, "fchown"):
        def _fchown(fd, uid, gid):  # noqa: ANN001 - POSIX signature
            return None

        os.fchown = _fchown
    if not hasattr(os, "chown"):
        def _chown(path, uid, gid):  # noqa: ANN001 - POSIX signature
            return None

        os.chown = _chown
