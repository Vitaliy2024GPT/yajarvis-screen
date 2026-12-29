# Складывает пакет для Джарвиса из собранной программы, страницы и описания.
import os, zipfile
os.chdir(os.path.dirname(os.path.abspath(__file__)))
os.makedirs("dist", exist_ok=True)
files = {"plugin.json": "plugin.json", "icon.svg": "icon.svg", "screen": "target/aarch64-unknown-linux-musl/release/screen"}
files.update({"web/" + f: "web/" + f for f in sorted(os.listdir("web"))})
with zipfile.ZipFile("dist/jarvis-plugin-arm64.zip", "w", zipfile.ZIP_DEFLATED) as z:
    for name, path in files.items():
        i = zipfile.ZipInfo(name, (2026, 12, 30, 0, 0, 0))
        i.compress_type = zipfile.ZIP_DEFLATED
        i.external_attr = (0o700 if name == "screen" else 0o600) << 16
        z.writestr(i, open(path, "rb").read())
print("dist/jarvis-plugin-arm64.zip", os.path.getsize("dist/jarvis-plugin-arm64.zip") // 1024, "КБ")
