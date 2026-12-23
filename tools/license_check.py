"""Inventory the locked Windows build. Python 3.11+, standard library only."""
import argparse
import hashlib
import json
import re
import subprocess
import tomllib
from pathlib import Path
from zipfile import ZipFile, ZIP_DEFLATED

ROOT = Path(__file__).resolve().parents[1]
STATIC = ROOT / "target/static"
BOM = ROOT / "licenses/RustCap.cdx.json"
TARGET = "x86_64-pc-windows-msvc"
ALLOWED = {"MIT", "Apache-2.0", "Unicode-3.0", "Zlib", "BSL-1.0", "Unlicense",
           "0BSD", "BSD-2-Clause", "BSD-3-Clause", "ISC"}
FONT_LICENSE = "(MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0"
NATIVE = {"ffmpeg": "GPL-2.0-or-later", "x264": "GPL-2.0-or-later", "ffnvcodec": "MIT"}
HOST = {"ffmpeg-bin2c":"MIT", "vcpkg-make":"MIT AND GPL-2.0-or-later",
        "vcpkg-cmake":"MIT", "vcpkg-cmake-get-vars":"MIT", "vcpkg-pkgconfig-get-modules":"MIT",
        "vcpkg-tool-meson":"Apache-2.0 AND MIT", "pkgconf":"LicenseRef-pkgconf-see-copyright"}
FEATURES = {"avcodec","avformat","gpl","nvcodec","swscale","x264"}
UPSTREAM = ROOT / "licenses/upstream"


def require(ok, reason):
    if not ok:
        raise ValueError(reason)


def license_for(name, expr):
    require(expr, f"{name}: license missing")
    expr = expr.replace("/", " OR ")
    if name == "epaint_default_fonts" and expr == FONT_LICENSE:
        return expr
    if expr in {"Apache-2.0 AND MIT", "(MIT OR Apache-2.0) AND Unicode-3.0"}:
        return expr
    require(set(expr.split(" OR ")) <= ALLOWED, f"{name}: review {expr}")
    return expr


def check_manifest(manifest):
    deps = manifest["dependencies"]
    require(len(deps) == 1 and deps[0]["name"] == "ffmpeg" and
            deps[0]["default-features"] is False and set(deps[0]["features"]) == FEATURES,
            "Unreviewed vcpkg dependency or features")


def check_ffmpeg(text):
    flags = dict(re.findall(r"^#define CONFIG_(\w+)\s+([01])$", text, re.M))
    for name, expected in {"NONFREE":"0", "GPL":"1", "LIBX264":"1", "NVENC":"1"}.items():
        require(flags.get(name) == expected, "Unexpected FFmpeg CONFIG_" + name)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def component(name, ref, license_id, version=None, checksum=None, kind="library"):
    obj = {"type":kind,"name":name,"bom-ref":ref,"licenses":[{"expression":license_id}]}
    if version:
        obj["version"] = version
    if checksum:
        obj["hashes"] = [{"alg":"SHA-256","content":checksum}]
    return obj


def properties(**pairs):
    return [{"name":"rustcap:"+k,"value":v} for k,v in pairs.items()]


def notice_files(folder):
    return sorted(p for p in folder.iterdir() if p.is_file() and
                  p.name.lower().startswith(("license","licence","copying","notice","copyright")))


def crate_notices(folder, name):
    files = notice_files(folder)
    if not files:
        commit = json.loads((folder/".cargo_vcs_info.json").read_text())["git"]["sha1"]
        source, = [p for p in UPSTREAM.glob("*/SOURCE.txt") if
                   p.read_text().strip().endswith("/"+commit)]
        files = notice_files(source.parent)
        require(files, f"No upstream license for {name}")
        files.append(source)
    if name == "epaint_default_fonts":
        for file in ("Hack-Regular.txt", "OFL.txt", "UFL.txt", "emoji-icon-font-mit-license.txt"):
            files.append(folder/"fonts"/file)
    return files


def inventory():
    manifest = json.loads((ROOT/"vcpkg.json").read_text())
    check_manifest(manifest)
    config = STATIC/"vcpkg/blds/ffmpeg/x64-rustcap-rel/config.h"
    if config.exists():
        check_ffmpeg(config.read_text(encoding="utf8"))
    else:
        print("Cached build: no config.h; checking installed features and locked recipe")
    meta = json.loads(subprocess.check_output(["cargo","metadata","--locked","--format-version","1",
                                               "--filter-platform",TARGET], cwd=ROOT))
    lock = tomllib.loads((ROOT/"Cargo.lock").read_text(encoding="utf8"))
    hashes = {(p["name"],p["version"]):p["checksum"] for p in lock["package"] if "checksum" in p}
    app_id = meta["resolve"]["root"]
    packages = {p["id"]:p for p in meta["packages"]}
    app = packages[app_id]
    require(app["license"] == "GPL-3.0-only", "Review project license")
    root = component("RustCap","RustCap",app["license"],app["version"],kind="application")
    root["properties"] = properties(target=TARGET,baseline=manifest["builtin-baseline"],
        recipes=digest(b"".join((ROOT/p).read_bytes().replace(b"\r\n",b"\n") for p in
                           ["vcpkg.json","triplets/x64-rustcap.cmake",".cargo/config.toml"])))
    ids = {app_id:"RustCap"}
    components = {}
    graph = {}
    notices = {"RustCap/LICENSE": ROOT/"LICENSE"}
    for pid,p in packages.items():
        if pid == app_id:
            continue
        name,version = p["name"],p["version"]
        require(p["source"]=="registry+https://github.com/rust-lang/crates.io-index",pid)
        folder = Path(p["manifest_path"]).parent
        ref = f"pkg:cargo/{name}@{version}"
        ids[pid] = ref
        key = f"{name}-{version}"
        for file in crate_notices(folder,name):
            notices[f"crates/{key}/{file.name}"] = file
        obj = component(name,ref,license_for(name,p["license"]),version,hashes[name,version])
        obj["purl"] = ref
        components[ref] = obj
    for node in meta["resolve"]["nodes"]:
        graph[ids[node["id"]]] = {ids[x] for x in node["dependencies"]}
    for triplet,policy in [("x64-rustcap",NATIVE),("x64-windows",HOST)]:
        share = STATIC/triplet/"share"
        paths = sorted(share.glob("*/vcpkg.spdx.json"))
        require({p.parent.name for p in paths} == set(policy), f"Review installed ports: {triplet}")
        for path in paths:
            pkgs = json.loads(path.read_text(encoding="utf8"))["packages"]
            port = pkgs[0]
            name = port["name"]
            ref = "vcpkg:"+name
            obj = component(name,ref,policy[name],port["versionInfo"])
            obj["properties"] = properties(triplet=triplet,recipe=port["downloadLocation"])
            if name in NATIVE:
                src = next(pkg for pkg in pkgs if pkg["SPDXID"]=="SPDXRef-resource-0")
                sha = next(x["checksumValue"] for x in src["checksums"] if x["algorithm"]=="SHA512")
                url = src["downloadLocation"]
                # vcpkg emits an unexpanded x264 port variable in the SPDX URL.
                if name == "x264" and url.endswith("@${ref}"):
                    url = url.split("@")[0] + "@b35605ace3ddf7c1a5d67a2eb553f034aef41d55"
                obj["externalReferences"] = [{"type":"vcs","url":url,
                    "hashes":[{"alg":"SHA-512","content":sha}]}]
            else:
                obj["scope"]="excluded"
                obj["properties"] += properties(role="build tool")
            if name=="ffmpeg":
                abi=(path.parent/"vcpkg_abi_info.txt").read_text()
                require(set(re.search(r"^features (.*)$",abi,re.M)[1].split(";"))==FEATURES|{"core"},
                        "Unexpected installed FFmpeg features")
            notices[f"vcpkg/{name}/copyright"] = path.parent/"copyright"
            components[ref]=obj
            graph[ref]=set()
    for block in (STATIC/"vcpkg/status").read_text(encoding="utf8").split("\n\n"):
        fields = dict(line.split(": ",1) for line in block.splitlines() if ": " in line)
        if "Package" in fields:
            name = "vcpkg:"+fields["Package"]
            for dep in fields.get("Depends","").split(", "):
                if dep:
                    target="vcpkg:"+dep.split(":")[0].split("[")[0]
                    require(target in components, target)
                    if target!=name:
                        graph[name].add(target)
    graph["RustCap"].update(["vcpkg:ffmpeg","vcpkg:x264"])
    graph["vcpkg:ffmpeg"].add("vcpkg:ffnvcodec")
    for file in (ROOT/"licenses/native").glob("*/*"):
        notices[file.relative_to(ROOT/"licenses").as_posix()]=file
    for file in sorted((ROOT/"design").glob("*-OFL.txt")):
        notices["fonts/"+file.name]=file
    for path in ["Labels.ttf","HTMLExamShop.png","RustCap-128.png","RustCap-Glass.ico"] + [
            "flags/"+p.name for p in sorted((ROOT/"design/flags").glob("*.png"))]:
        ref = "asset:"+path
        lic = "OFL-1.1" if path=="Labels.ttf" else (
            "LicenseRef-Flagpedia-Public-Domain" if path.startswith("flags/") else "GPL-3.0-only")
        components[ref]=component(path,ref,lic,checksum=digest((ROOT/"design"/path).read_bytes()),kind="file")
        graph["RustCap"].add(ref)
        graph[ref]=set()
    require(all(file.stat().st_size>0 for file in notices.values()), "Empty notice")
    root["properties"] += properties(notices=digest(b"".join(
        key.encode("utf8")+b"\0"+hashlib.sha256(file.read_bytes().replace(b"\r\n",b"\n")).digest()
        for key,file in sorted(notices.items()))))
    bom={"bomFormat":"CycloneDX","specVersion":"1.6","version":1,"metadata":{"component":root},
         "components":[components[key] for key in sorted(components)],
         "dependencies":[{"ref":key,"dependsOn":sorted(graph[key])} for key in sorted(graph)]}
    return bom,notices


def main():
    parser=argparse.ArgumentParser()
    parser.add_argument("--update",action="store_true",help="Write a candidate inventory for manual review")
    args=parser.parse_args()
    bom,notices=inventory()
    if args.update:
        BOM.write_text(json.dumps(bom,indent=2,ensure_ascii=False)+"\n",encoding="utf8",newline="\n")
    require(json.loads(BOM.read_text(encoding="utf8"))==bom,
            "SBOM differs. Review dependencies before approving a new inventory.")
    with ZipFile(ROOT/"target/RustCap-notices.zip","w",ZIP_DEFLATED,strict_timestamps=False) as archive:
        for name,path in sorted(notices.items()):
            archive.write(path,name)
        archive.write(ROOT/"THIRD_PARTY.md","THIRD_PARTY.md")
        archive.write(ROOT/"licenses/README.md","licenses/README.md")
        archive.write(BOM,BOM.name)
    print(f"Verified {len(bom['components'])} components and {len(notices)} notice files")


if __name__=="__main__":
    main()
