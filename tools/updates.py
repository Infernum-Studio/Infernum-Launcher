#!/usr/bin/env python3

import argparse
import base64
import binascii
import hashlib
import json
import os
import shutil
import sys
import time
from pathlib import Path

from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
from cryptography.hazmat.primitives.asymmetric.mldsa import MLDSA87PrivateKey

ROOT = Path(__file__).resolve().parent.parent
KEYS = ROOT / "src-tauri" / "keys"
KEY_ENV = "UPDATES_SIGNING_KEY"
MLDSA_CONTEXT = b"infernum-updates-v1"
DOWNLOADS = "https://github.com/Infernum-Studio/Infernum-Launcher/releases/download"

FILES = [
    ("*-setup.exe", "infernum-launcher_{v}_x64-setup.exe", "windows-x86_64-nsis"),
    ("*.AppImage", "infernum-launcher_x86_64.AppImage", "linux-x86_64-appimage"),
    ("*.deb", "infernum-launcher_{v}_amd64.deb", None),
    ("*.rpm", "infernum-launcher-{v}-1.x86_64.rpm", None),
    ("*.pkg.tar.zst", "infernum-launcher-bin-{v}-1-x86_64.pkg.tar.zst", None),
]


class UpdateError(Exception):
    pass


def b64(raw: bytes) -> str:
    return base64.b64encode(raw).decode("ascii")


class SigningKey:
    """64 bytes: semilla Ed25519 + semilla ML-DSA-87."""

    def __init__(self, seeds: bytes):
        self.ed25519 = Ed25519PrivateKey.from_private_bytes(seeds[:32])
        self.mldsa = MLDSA87PrivateKey.from_seed_bytes(seeds[32:])
        raw = self.ed25519.public_key().public_bytes_raw()
        self.key_id = raw[:8]

    @classmethod
    def from_env(cls) -> "SigningKey":
        try:
            seeds = base64.b64decode(os.environ.get(KEY_ENV, "").strip(), validate=True)
        except (binascii.Error, ValueError):
            seeds = b""
        if len(seeds) != 64:
            raise UpdateError(f"{KEY_ENV} falta o no es válida (mira update key en el README)")
        return cls(seeds)

    def public_files(self) -> dict[str, str]:
        raw = self.ed25519.public_key().public_bytes_raw()
        return {
            "updates.pub": "untrusted comment: minisign public key: infernum-launcher updates\n"
            + b64(b"Ed" + self.key_id + raw)
            + "\n",
            "updates.mldsa.pub": b64(self.mldsa.public_key().public_bytes_raw()) + "\n",
        }

    def check_public(self, keys: Path) -> None:
        for name, text in self.public_files().items():
            if (keys / name).read_text("ascii") != text:
                raise UpdateError(f"{KEY_ENV} no corresponde a {keys / name}")

    def minisign(self, data: bytes) -> str:
        signature = self.ed25519.sign(hashlib.blake2b(data).digest())
        trusted = f"timestamp:{int(time.time())}\tfile:latest.json"
        return (
            "untrusted comment: infernum-launcher updates\n"
            f"{b64(b'ED' + self.key_id + signature)}\n"
            f"trusted comment: {trusted}\n"
            f"{b64(self.ed25519.sign(signature + trusted.encode()))}\n"
        )

    def sign(self, manifest: str) -> str:
        data = manifest.encode()
        return json.dumps(
            {
                "manifest": manifest,
                "minisign": self.minisign(data),
                "mldsa": b64(self.mldsa.sign(data, MLDSA_CONTEXT)),
            }
        )


def release(artifacts: Path, out: Path, version: str, keys: Path = KEYS) -> None:
    key = SigningKey.from_env()
    key.check_public(keys)
    out.mkdir(parents=True)
    files = {}
    for pattern, name, target in FILES:
        found = [p for p in artifacts.rglob(pattern) if p.is_file()]
        if len(found) != 1:
            raise UpdateError(f"se esperaba un {pattern} y hay {len(found)}")
        if pattern != "*.AppImage" and version not in found[0].name:
            raise UpdateError(f"{found[0].name} no es de la versión {version}")
        dest = out / name.format(v=version)
        shutil.copyfile(found[0], dest)
        if target:
            with dest.open("rb") as f:
                sha512 = hashlib.file_digest(f, "sha512").hexdigest()
            files[target] = {
                "url": f"{DOWNLOADS}/v{version}/{dest.name}",
                "size": dest.stat().st_size,
                "sha512": sha512,
            }
    manifest = json.dumps({"version": version, "files": files})
    (out / "latest.json").write_text(key.sign(manifest) + "\n", "utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("artifacts", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("version")
    args = parser.parse_args()
    try:
        release(args.artifacts, args.out, args.version)
    except (OSError, UpdateError) as err:
        print(f"error: {err}", file=sys.stderr)
        return 1
    print(f"ok: {args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
