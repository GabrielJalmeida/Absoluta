"""Integration smoke for the actual Inno EXEs on a disposable Windows runner."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time
import winreg as reg

from distribution import reject_local_operator_members, sha, smoke

STATE = r"Software\Absoluta\Installer"
ENV = "Environment"
EXT = r"Software\Classes\.abs"
PROG = r"Software\Classes\Absoluta.Source"
FLAGS = reg.KEY_READ | reg.KEY_WOW64_64KEY


def get(key, name=""):
    try:
        with reg.OpenKey(reg.HKEY_CURRENT_USER, key, 0, FLAGS) as k:
            return reg.QueryValueEx(k, name)
    except FileNotFoundError:
        return None


def set_value(key, name, value, kind=reg.REG_SZ):
    with reg.CreateKeyEx(reg.HKEY_CURRENT_USER, key, 0, reg.KEY_WRITE | reg.KEY_WOW64_64KEY) as k:
        reg.SetValueEx(k, name, 0, kind, value)


def restore(key, name, old):
    if old is not None:
        set_value(key, name, *old)
    else:
        try:
            with reg.OpenKey(reg.HKEY_CURRENT_USER, key, 0, reg.KEY_SET_VALUE | reg.KEY_WOW64_64KEY) as k:
                reg.DeleteValue(k, name)
        except FileNotFoundError:
            pass


def run(path, options, log):
    args = [str(path), "/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", f"/LOG={log}", *options]
    subprocess.run(args, check=True, timeout=180)


def installed(folder, payload, mode, path_expected, assoc):
    reject_local_operator_members(p.relative_to(folder).as_posix() for p in folder.rglob('*'))
    binary = folder / "absoluta.exe"
    assert sha(binary) == sha(payload / "absoluta.exe"), "installed executable differs from verified package"
    for name in ("BUILD.json", "THIRD-PARTY.json", "LICENSE-MIT", "LICENSE-APACHE"):
        assert sha(folder / name) == sha(payload / name), name
    assert get(STATE, "Mode")[0] == mode
    assert get(ENV, "Path")[0] == path_expected
    icon = folder / "absoluta-file.ico"
    assert icon.is_file()
    assert sha(icon) == sha(payload / "absoluta-file.ico")
    assert sha(folder / "absoluta-language.vsix") == sha(payload / "absoluta-language.vsix")
    assert icon.read_bytes()[:6] == b"\x00\x00\x01\x00\x07\x00"
    if assoc:
        assert get(PROG + r"\DefaultIcon")[0] == str(icon) + ",0"
        command = get(PROG + r"\shell\open\command")[0]
        assert "notepad.exe" in command.lower() and '"%1"' in command, command
        assert "absoluta.exe" not in command.lower()
        assert get(EXT + r"\OpenWithProgids", "Absoluta.Source") is not None
    smoke(binary, mode)


def uninstall(folder, log):
    exe = next(folder.glob("unins*.exe"))
    run(exe, [], log)
    deadline = time.monotonic() + 30
    # The Inno uninstaller launches a temporary child; the original EXE can
    # still exist after the initiating process has returned. Wait for all
    # uninstaller-owned files, not only the main CLI, before reinstalling.
    def still_removing():
        return ((folder / "absoluta.exe").exists()
                or any(folder.glob("unins*.exe"))
                or any(folder.glob("unins*.dat"))
                or (folder / "_unins-done.tmp").exists()
                or get(STATE, "InstallDir") is not None)
    while still_removing() and time.monotonic() < deadline:
        time.sleep(0.2)
    assert not still_removing(), "uninstaller cleanup did not finish"
    assert not (folder / "absoluta-file.ico").exists()
    assert not (folder / "absoluta-language.vsix").exists()
    assert get(STATE, "InstallDir") is None
    assert get(STATE, "ManagedPath") is None
    assert get(EXT + r"\OpenWithProgids", "Absoluta.Source") is None


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--output", type=Path, required=True)
    p.add_argument("--payload-root", type=Path, required=True)
    a = p.parse_args()
    if os.environ.get("GITHUB_ACTIONS") != "true" or os.environ.get("RUNNER_OS") != "Windows":
        raise RuntimeError("This test mutates HKCU: run only on a disposable Windows CI runner")
    if get(STATE, "InstallDir") is not None or get(PROG) is not None:
        raise RuntimeError("Runner has an existing Absoluta installation")
    old_path, old_ext = get(ENV, "Path"), get(EXT)
    logs = a.output / "installer-test-logs"
    logs.mkdir()
    prefix = "absoluta-0.1.0-windows-x86_64-"
    standard = a.output / (prefix + "standard-setup.exe")
    experimental = a.output / (prefix + "experimental-setup.exe")
    with tempfile.TemporaryDirectory(prefix="Absoluta setup test ") as temp:
        folder = Path(temp) / "Absoluta custom folder"
        base = r"%USERPROFILE%\bin;C:\Unrelated entry;"
        result = base + ";" + str(folder)
        try:
            set_value(ENV, "Path", base, reg.REG_EXPAND_SZ)
            set_value(EXT, "", "Existing.Editor")
            opts = [f"/DIR={folder}", "/TASKS=addtopath,associate"]
            run(standard, opts, logs / "install-standard.log")
            installed(folder, a.payload_root / "standard", "standard", result, True)
            assert get(ENV, "Path")[1] == reg.REG_EXPAND_SZ
            assert get(EXT)[0] == "Existing.Editor"
            assert Path(shutil.which("absoluta.exe", path=os.path.expandvars(result))) == folder / "absoluta.exe"
            user_file = folder / "user-created.txt"
            user_file.write_text("keep", encoding="utf-8")
            run(experimental, opts, logs / "upgrade-experimental.log")
            installed(folder, a.payload_root / "experimental", "experimental", result, True)
            assert user_file.read_text("utf-8") == "keep"
            uninstall(folder, logs / "uninstall-upgrade.log")
            assert get(ENV, "Path") == (base, reg.REG_EXPAND_SZ)
            assert get(EXT)[0] == "Existing.Editor"
            assert user_file.read_text("utf-8") == "keep"
            user_file.unlink()
            # An existing matching PATH entry must never be claimed or removed.
            set_value(ENV, "Path", result, reg.REG_SZ)
            run(standard, [f"/DIR={folder}", "/TASKS=addtopath"], logs / "install-preexisting.log")
            installed(folder, a.payload_root / "standard", "standard", result, False)
            assert get(STATE, "ManagedPath") is None
            uninstall(folder, logs / "uninstall-preexisting.log")
            assert get(ENV, "Path") == (result, reg.REG_SZ)
            # Allow installation without PATH or association changes.
            set_value(ENV, "Path", base, reg.REG_EXPAND_SZ)
            run(experimental, [f"/DIR={folder}", "/TASKS="], logs / "install-no-tasks.log")
            installed(folder, a.payload_root / "experimental", "experimental", base, False)
            uninstall(folder, logs / "uninstall-no-tasks.log")
            assert get(ENV, "Path") == (base, reg.REG_EXPAND_SZ)
            assert get(EXT)[0] == "Existing.Editor"
        finally:
            current = next(folder.glob("unins*.exe"), None)
            if current and get(STATE, "InstallDir") is not None:
                try:
                    run(current, [], logs / "cleanup.log")
                finally:
                    restore(ENV, "Path", old_path)
                    restore(EXT, "", old_ext)
            else:
                restore(ENV, "Path", old_path)
                restore(EXT, "", old_ext)
    print("PASS: standard install, experimental upgrade, PATH ownership/type, association, opt-out, uninstall and user-file preservation")


if __name__ == "__main__":
    main()
