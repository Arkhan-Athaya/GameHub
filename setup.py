"""Start GameHub using a running MySQL server or a local XAMPP installation."""

import argparse
import os
from pathlib import Path
import shutil
import socket
import subprocess
import sys
import time
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parent
DEFAULT_URL = "mysql://root:@127.0.0.1:3306/gamehub_db"


def reachable(host: str, port: int) -> bool:
    try:
        with socket.create_connection((host, port), timeout=1):
            return True
    except OSError:
        return False


def xampp_mysql() -> Path | None:
    configured = os.environ.get("XAMPP_HOME")
    if sys.platform == "win32":
        base = Path(configured or (os.environ.get("SystemDrive", "C:") + "/xampp"))
        candidates = (base / "mysql" / "bin" / "mysqld.exe",)
    elif sys.platform == "darwin":
        base = Path(configured or "/Applications/XAMPP/xamppfiles")
        candidates = (base / "xampp", base / "lampp")
    else:
        base = Path(configured or "/opt/lampp")
        candidates = (base / "lampp",)
    return next((candidate for candidate in candidates if candidate.is_file()), None)


def start_mysql(port: int) -> subprocess.Popen | None:
    xampp = xampp_mysql()
    if xampp:
        if sys.platform == "win32":
            config = xampp.with_name("my.ini")
            if not config.is_file():
                raise RuntimeError("Buka XAMPP Control Panel dan klik Start pada MySQL.")
            print("Menyalakan MySQL XAMPP…", flush=True)
            return subprocess.Popen(
                [str(xampp), f"--defaults-file={config}", "--console"],
                cwd=xampp.parents[2],
            )
        command = [str(xampp), "startmysql"]
    elif sys.platform.startswith("linux") and shutil.which("systemctl"):
        available = subprocess.run(
            ["systemctl", "list-unit-files", "--no-legend", "mariadb.service", "mysqld.service", "mysql.service"],
            capture_output=True, text=True,
        )
        service = next((line.split()[0] for line in available.stdout.splitlines() if line.startswith(
            ("mariadb.service ", "mysqld.service ", "mysql.service ")
        )), None)
        if not service:
            raise RuntimeError(f"Pasang XAMPP atau MariaDB dan jalankan MySQL di port {port}.")
        command = ["systemctl", "start", service]
    else:
        raise RuntimeError(f"Nyalakan MySQL di panel XAMPP pada port {port}.")

    if os.geteuid() != 0:
        if not shutil.which("sudo"):
            raise RuntimeError(f"Nyalakan MySQL secara manual di port {port}.")
        command.insert(0, "sudo")
    print("Menyalakan MySQL lokal. Sistem mungkin meminta kata sandi administrator.", flush=True)
    subprocess.run(command, check=True)
    return None


def logic_python() -> Path:
    venv = ROOT / ".venv"
    return venv / ("Scripts/python.exe" if sys.platform == "win32" else "bin/python")


def install_logic() -> Path:
    interpreter = logic_python()
    if not interpreter.is_file():
        subprocess.run([sys.executable, "-m", "venv", str(ROOT / ".venv")], check=True)
    installed = subprocess.run(
        [str(interpreter), "-c", "import pymysql"], capture_output=True
    )
    if installed.returncode:
        subprocess.run(
            [str(interpreter), "-m", "pip", "install", "-r", "python_logic/requirements.txt"],
            cwd=ROOT, check=True,
        )
    return interpreter


def main(full: bool = False) -> int:
    parser = argparse.ArgumentParser(description="Jalankan GameHub di http://127.0.0.1:3000.")
    parser.add_argument("--with-logic", action="store_true", help="Pasang PyMySQL untuk panel Python Logic.")
    parser.add_argument("--demo", action="store_true", help="Gunakan database dan portal demo.")
    parser.add_argument("command", nargs="?", choices=("user-add",), help="Buat akun dari terminal.")
    parser.add_argument("role", nargs="?", choices=("member", "gm", "admin"))
    parser.add_argument("username", nargs="?")
    args = parser.parse_args()
    if full and args.demo:
        parser.error('Mode demo tersedia melalui setup.py --demo.')
    if args.command and (not args.role or not args.username or args.demo):
        parser.error("Gunakan: setup.py user-add <member|gm|admin> <username>")

    cargo = shutil.which("cargo")
    if not cargo:
        candidate = Path.home() / ".cargo" / "bin" / ("cargo.exe" if sys.platform == "win32" else "cargo")
        cargo = str(candidate) if candidate.is_file() else None
    if not cargo:
        raise RuntimeError("Pasang Rust stable lewat https://rustup.rs, lalu buka ulang terminal.")

    env = os.environ.copy()
    endpoint = urlsplit(env.get("DATABASE_URL", DEFAULT_URL))
    if endpoint.scheme != "mysql" or not endpoint.hostname:
        raise RuntimeError("DATABASE_URL harus memakai mysql://… dan mencantumkan alamat server.")
    host, port = endpoint.hostname, endpoint.port or 3306
    server = None
    try:
        if not reachable(host, port):
            if host not in ("127.0.0.1", "localhost") or port != 3306:
                raise RuntimeError(f"Database {host}:{port} tidak dapat dihubungi. Nyalakan server dan cek DATABASE_URL.")
            server = start_mysql(port)
            deadline = time.monotonic() + 20
            while not reachable(host, port):
                if (server is not None and server.poll() is not None) or time.monotonic() >= deadline:
                    raise RuntimeError(f"MySQL belum siap di {host}:{port}. Cek log MySQL di XAMPP atau MariaDB.")
                time.sleep(0.4)

        if (args.with_logic or full) and "GAMEHUB_PYTHON" not in env:
            env["GAMEHUB_PYTHON"] = str(install_logic())
        elif logic_python().is_file():
            env.setdefault("GAMEHUB_PYTHON", str(logic_python()))

        command = [cargo, "run", "--locked"]
        if args.command:
            command.extend(["--", "user-add", args.role, args.username])
        elif args.demo:
            command.extend(["--", "--demo"])
        elif full:
            command.extend(["--", "--full"])
        print("GameHub Full · marketplace live" if full else "GameHub Standard · katalog lokal", flush=True)
        return subprocess.run(command, cwd=ROOT, env=env).returncode
    finally:
        if server is not None and server.poll() is None:
            # MySQL is a persistent XAMPP service. Stop it through XAMPP after GameHub exits.
            print("MySQL XAMPP masih berjalan. Gunakan Stop pada XAMPP Control Panel jika perlu.")


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (OSError, RuntimeError, subprocess.CalledProcessError, ValueError) as exc:
        print(f"Setup GameHub: {exc}", file=sys.stderr)
        raise SystemExit(1)
    except KeyboardInterrupt:
        raise SystemExit(130)
