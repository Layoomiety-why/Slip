"""Sign a Slip Windows release locally with the publisher's DPAPI-protected key."""
import os
import sys
from pathlib import Path
import win32crypt
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey

secret = Path(os.environ["LOCALAPPDATA"], "SlipBuild", "release-key.dpapi")
public = Path(__file__).parent / "assets/update.pub"
if sys.argv[1:] == ["--init"]:
    if public.exists() or secret.exists():
        sys.exit("Signing key already initialized")
    key = Ed25519PrivateKey.generate()
    secret.parent.mkdir(exist_ok=True, parents=True)
    with secret.open("xb") as f:
        f.write(win32crypt.CryptProtectData(key.private_bytes_raw(), "Slip release", None, None, None, 0))
    public.write_bytes(key.public_key().public_bytes_raw())
else:
    tag, exe, output = sys.argv[1:]
    key = Ed25519PrivateKey.from_private_bytes(win32crypt.CryptUnprotectData(secret.read_bytes(), None, None, None, 0)[1])
    if key.public_key().public_bytes_raw() != public.read_bytes():
        sys.exit("Signing key mismatch")
    message = b"Slip-windows-x64\0" + tag.encode("ascii") + b"\0" + Path(exe).read_bytes()
    signature = key.sign(message)
    key.public_key().verify(signature, message)
    Path(output).write_bytes(signature)
