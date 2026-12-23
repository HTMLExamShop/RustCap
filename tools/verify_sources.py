"""Check the dependency-source archive against the reviewed inventory."""
from hashlib import sha256, sha512
import json
from pathlib import Path
import sys
from zipfile import ZipFile

from license_check import BOM, require

components = json.loads(BOM.read_text(encoding="utf8"))["components"]
crates = {"crates/" + c["name"] + "-" + c["version"] + ".crate": c["hashes"][0]["content"]
          for c in components if c.get("purl", "").startswith("pkg:cargo/")}
native = {c["name"]: c["externalReferences"][0]["hashes"][0]["content"]
          for c in components if c["bom-ref"].startswith("vcpkg:") and "externalReferences" in c}
with ZipFile(Path(sys.argv[1])) as archive:
    names = archive.namelist()
    require(len(names) == len(set(names)) and archive.testzip() is None, "Invalid archive")
    require({n for n in names if n.startswith("crates/")} == crates.keys(), "Unexpected crate list")
    for filename, expected in crates.items():
        require(sha256(archive.read(filename)).hexdigest() == expected, filename)
    archives = [n for n in names if n.startswith("native/")]
    require(sorted(sha512(archive.read(n)).hexdigest() for n in archives) ==
            sorted(native.values()), "Native source mismatch")
    for port in native:
        require(f"ports/{port}/portfile.cmake" in names, port)
print(f"Verified {len(crates)} crates and {len(native)} native source archives")
