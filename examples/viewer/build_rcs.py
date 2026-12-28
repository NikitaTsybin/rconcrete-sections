"""Rebuild the parser embedded in both versions of the standalone viewer."""
from base64 import b64encode
import json
from pathlib import Path
import subprocess

HERE = Path(__file__).resolve().parent
result = subprocess.run(
    ["cargo", "build", "--release", "--no-default-features", "--target", "wasm32-unknown-unknown",
     "--example", "rcs_wasm", "--message-format=json-render-diagnostics"],
    cwd=HERE.parents[1], check=True, stdout=subprocess.PIPE,
)
wasm, = (Path(f) for line in result.stdout.splitlines()
         for f in json.loads(line).get("filenames", []) if f.endswith(".wasm"))
(HERE / "rcs.wasm.b64").write_bytes(b64encode(wasm.read_bytes()))
print(wasm.name, wasm.stat().st_size)
