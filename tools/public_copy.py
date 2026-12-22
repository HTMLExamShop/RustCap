"""Copy a release executable with fixed-width native diagnostic paths."""
from pathlib import Path
import re
import sys

root = Path.cwd()
image = Path(sys.argv[1]).read_bytes()
for path in (str(root), root.as_posix()):
    prefix = path.encode()
    public = b"C:/build/RustCap".ljust(len(prefix), b"_")
    if len(public) != len(prefix):
        raise ValueError("Use a longer build path")
    image = re.sub(re.escape(prefix), public, image, flags=re.I)
    wide = path.encode("utf-16-le")
    image = re.sub(re.escape(wide), public.decode().encode("utf-16-le"), image, flags=re.I)
Path(sys.argv[2]).write_bytes(image)
