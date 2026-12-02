"""Build each user ELF at its assigned load address."""

from pathlib import Path
import subprocess


BASE_ADDRESS = 0x80400000
APP_SIZE_LIMIT = 0x20000


def main():
    for app_id, source in enumerate(sorted(Path("src/bin").glob("*.rs"))):
        address = BASE_ADDRESS + app_id * APP_SIZE_LIMIT
        print(f"[build.py] {source.stem} entry = {address:#x}", flush=True)
        subprocess.run(
            [
                "cargo", "rustc", "--release", "--bin", source.stem, "--",
                "-C", f"link-arg=--defsym=APP_BASE_ADDRESS={address:#x}",
            ],
            check=True,
        )


if __name__ == "__main__":
    main()
