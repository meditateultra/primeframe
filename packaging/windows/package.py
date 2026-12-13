"""Package a native or cross-built x64 binary with NSIS and the offline VC++ runtime."""

import argparse
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import tempfile
import urllib.request


def check_x64(path):
    with path.open("rb") as stream:
        if stream.read(2) != b"MZ":
            raise ValueError(f"{path} is not a Windows binary")
        stream.seek(0x3C)
        pe_offset = struct.unpack("<I", stream.read(4))[0]
        stream.seek(pe_offset)
        signature, machine = struct.unpack("<4sH", stream.read(6))
        if signature != b"PE\0\0" or machine != 0x8664:
            raise ValueError(f"{path} is not an x64 Windows binary")


def main():
    root = Path(__file__).resolve().parents[2]
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", nargs="?", default=root / "target/release/primeframe.exe")
    parser.add_argument("--redist", default=os.environ.get("VC_REDIST_PATH"))
    parser.add_argument("--makensis", default=shutil.which("makensis"))
    args = parser.parse_args()
    if not args.makensis:
        parser.error("Install NSIS and put makensis on PATH, or pass --makensis.")

    binary = Path(args.binary).absolute()
    check_x64(binary)
    dlls = sorted(p for p in binary.parent.iterdir() if p.suffix.lower() == ".dll")
    if not any(p.name.lower() == "directml.dll" for p in dlls):
        parser.error("DirectML.dll is missing beside the binary; rebuild with ort copy-dylibs.")
    for dll in dlls:
        check_x64(dll)

    version = re.search(
        r'^version = "([^"]+)"', (root / "Cargo.toml").read_text(encoding="utf-8"), re.M
    )[1]
    output = root / "dist" / f"PrimeFrame-{version}-Windows-x64-Setup.exe"
    output.parent.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="primeframe-windows-") as temporary:
        stage = Path(temporary)
        payload = stage / "PrimeFrame"
        models = payload / "assets/models"
        models.mkdir(parents=True)
        shutil.copy2(binary, payload / binary.name)
        for dll in dlls:
            # Follow cargo's symlinks so the installer contains the actual DLL bytes.
            shutil.copy2(dll, payload / dll.name, follow_symlinks=True)
        shutil.copy2(root / "assets/models/nima_mobilenet.onnx", models)

        redist = stage / "vc_redist.x64.exe"
        if args.redist:
            shutil.copy2(args.redist, redist)
        else:
            urllib.request.urlretrieve("https://aka.ms/vc14/vc_redist.x64.exe", redist)
        if redist.stat().st_size < 1_000_000 or redist.read_bytes()[:2] != b"MZ":
            raise ValueError("The Microsoft VC++ runtime download is invalid")

        uninstall_files = stage / "uninstall-files.nsh"
        files = sorted(p.relative_to(payload) for p in payload.rglob("*") if p.is_file())
        uninstall_files.write_text(
            "".join(f'Delete "$INSTDIR\\{str(p).replace("/", chr(92))}"\n' for p in files),
            encoding="utf-8",
        )
        definitions = {
            "OUTPUT": output,
            "VERSION": version,
            "ICON": root / "assets/branding/primeframe-deep.ico",
            "PAYLOAD": payload,
            "REDIST": redist,
            "UNINSTALL_FILES": uninstall_files,
        }
        prefix = "/" if os.name == "nt" else "-"
        subprocess.run(
            [args.makensis, f"{prefix}INPUTCHARSET", "UTF8",
             *(f"{prefix}D{key}={value}" for key, value in definitions.items()),
             str(root / "packaging/windows/installer.nsi")],
            cwd=root, check=True,
        )
    print(f"Created {output} ({output.stat().st_size:,} bytes)")


if __name__ == "__main__":
    main()
