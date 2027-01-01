#!/usr/bin/env bash
# Exercise the extracted Linux package with a disposable profile and private X server.
# Uses the same public test address as wallet.rs. Only disposable test keys. No signing or mining.
set -euo pipefail
if [[ $EUID == 0 || $# != 1 ]]; then
  echo "Run as an ordinary user: bash tests/linux-ui.sh path/to/MyMFC_amd64.deb" >&2
  exit 1
fi
if [[ -d /usr/lib/mymfc/mining/1.10.4 ]]; then
  echo "Use a clean test environment without installed mining components to avoid hardware queries." >&2
  exit 1
fi
work=$(mktemp -d /tmp/mymfc-ui.XXXXXXXX)
trap 'rm -rf -- "$work"' EXIT
dpkg-deb -x "$1" "$work/pkg"
mkdir -m 700 "$work/home" "$work/runtime"
mkdir -p src-tauri/target/linux-ui
cd src-tauri/target/linux-ui
umask 022
env -i HOME="$work/home" XDG_RUNTIME_DIR="$work/runtime" LANG=C.UTF-8 PATH=/usr/bin:/bin \
  xvfb-run -a -s "-screen 0 1370x900x24 -nolisten tcp" dbus-run-session -- \
  python3 -u - "$work/pkg/usr/bin/mymfc" <<'PY'
import sys
import time
import subprocess
import gi
from pathlib import Path
from PIL import ImageGrab

gi.require_version("Atspi", "2.0")
gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
from gi.repository import Gdk, Gtk
from gi.repository import Atspi as a

a.init()
address = "mfcx1qr0q6mcy33zau35pvz8qnt87z02mzmrp04ehd7n0d4m67rg8c4axwm22jed"


def nodes(node):
    yield node
    for i in range(node.get_child_count()):
        yield from nodes(node.get_child_at_index(i))


def find(name, role=None, timeout=6):
    until = time.monotonic() + timeout
    while time.monotonic() < until:
        try:
            for n in nodes(a.get_desktop(0)):
                if (
                    n.get_name() == name
                    or (
                        n.get_role_name() == "entry"
                        and n.get_name().startswith(name + " ")
                    )
                ) and (not role or n.get_role_name() == role):
                    return n
        except Exception:
            pass
        time.sleep(0.18)
    raise AssertionError(name)


def xd(*args):
    return subprocess.check_output(["xdotool", *args], text=True, timeout=10).strip()


def click(name, role="button"):
    n = find(name, role)
    r = n.get_extents(a.CoordType.SCREEN)
    xd("mousemove", str(r.x + r.width // 2), str(r.y + r.height // 2), "click", "1")
    time.sleep(0.23)


def fill(name, value):
    click(name, None)
    xd("key", "ctrl+a")
    xd("type", "--delay", "8", value)
    time.sleep(0.12)


def shot(name):
    time.sleep(0.3)
    ImageGrab.grab().save(name + ".png")


def focus_picker(title):
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline:
        try:
            picker = xd("search", "--onlyvisible", "--name", "^" + title + "$").splitlines()[0]
        except (subprocess.CalledProcessError, IndexError):
            time.sleep(0.1)
            continue
        xd("windowfocus", "--sync", picker)
        return picker
    raise AssertionError("File dialog did not open")


def accept_picker(picker, wid):
    # Xvfb has no window manager to restore focus when a transient closes.
    xd("key", "Return")
    deadline = time.monotonic() + 10
    while time.monotonic() < deadline:
        try:
            focused = xd("getwindowfocus", "-f")
        except subprocess.CalledProcessError:
            focused = ""
        if focused != picker:
            xd("windowfocus", "--sync", wid)
            return
        time.sleep(0.05)
    raise AssertionError("File dialog did not close")


def switch_away_and_back(wid):
    # A second native window gives WebKit a real focus transition under Xvfb.
    other = Gtk.Window(title="MyMFC focus fixture")
    other.show_all()
    try:
        while Gtk.events_pending():
            Gtk.main_iteration_do(False)
        fixture = xd("search", "--onlyvisible", "--name", "^MyMFC focus fixture$").splitlines()[0]
        xd("windowfocus", "--sync", fixture)
        assert xd("getwindowfocus") == fixture
        time.sleep(0.6)
        xd("windowfocus", "--sync", wid)
    finally:
        other.destroy()


def launch(first=False):
    proc = subprocess.Popen([sys.argv[1]], stdin=subprocess.DEVNULL)
    if first:
        find("Continue", "button", timeout=12)
        click("Continue")
    find("My wallet", "button", timeout=12)
    wid = xd(
        "search", "--onlyvisible", "--pid", str(proc.pid), "--name", "MyMFC for MFCoin"
    ).splitlines()[0]
    xd("windowfocus", wid)
    return proc, wid


proc, wid = launch(first=True)
try:
    find("No wallets yet", "heading")
    time.sleep(1)
    shot("initial")
    profile = Path.home() / ".local/share/com.fraille.mymfc"
    assert (profile.stat().st_mode & 0o777) == 0o700
    for page in ["Mining setup", "Hardware", "Node", "Logs", "Settings"]:
        click(page)
        xd("mousemove", "2", "2")
        shot(page)
    find("Verify files")
    click("My wallet")
    click("Watch address")
    fill("Public wallet address", address[:-1] + "a")
    click("Add address")
    find("Public wallet address")
    shot("invalid")
    assert not any(n.get_name() == "Selected wallet" for n in nodes(a.get_desktop(0)))
    fill("Public wallet address", address)
    click("Add address")
    find("Selected wallet", "heading")
    click("My wallet")
    click("Receive")
    find("Mainnet receive QR")
    time.sleep(1.4)
    shot("qr")
    click("Copy address")
    assert Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD).wait_for_text() == address
    xd("windowsize", wid, "800", "580")
    time.sleep(0.5)
    find("Mainnet receive QR")
    shot("compact")
    xd("windowsize", wid, "1216", "814")
    time.sleep(0.5)
    click("Hide balance")
    find("Show balance")
    click("Privacy mode", "toggle button")
    assert not any(
        n.get_name() in [address, "Mainnet receive QR"] for n in nodes(a.get_desktop(0))
    )
    click("Privacy mode", "toggle button")
    click("Contacts")
    click("Add contact")
    fill("Contact name", "Demo")
    fill("Mainnet address", address)
    click("Save contact")
    find("Address book · 1", "heading")
    shot("contacts")
    print("Address, QR, clipboard, masking, privacy, contacts OK")
    for page in ["Overview", "Miners", "Blocks", "Settings"]:
        click(page)
        xd("mousemove", "2", "2")
        time.sleep(2 if page == "Overview" else 0.6)
        shot(page)
    proc.terminate()
    proc.wait(timeout=5)
    # Model an older profile with broad file permissions inside this disposable home.
    for name in ["history.sqlite", "wallet-v1.sqlite"]:
        (profile / name).chmod(0o644)
    time.sleep(0.6)
    proc, wid = launch()
    find("Receive")
    click("Contacts")
    find("Address book · 1", "heading")
    click("Remove")
    click("Confirm removal")
    find("Address book · 0", "heading")
    click("Manage")
    click("Remove")
    click("Remove address")
    click("My wallet")
    find("No wallets yet", "heading")
    for name in ["history.sqlite", "wallet-v1.sqlite"]:
        assert (profile / name).stat().st_mode & 0o077 == 0
    print("Reopen, persisted data, profile permissions, remove OK")
    click("Create wallet")
    click("Generate 12 words")
    find("I wrote them down", timeout=12)
    click("Cancel")
    click("Restore from phrase")
    fill("English recovery phrase", "abandon "*11+"about")
    click("Preview address")
    fill("New local password", "synthetic-pass1")
    fill("Repeat password", "synthetic-pass1")
    click("Encrypt and save")
    find("Lock now", timeout=15)
    switch_away_and_back(wid)
    click("Lock now")
    find("Unlock view")
    fill("Local password", "synthetic-pass1")
    click("Unlock view")
    find("Lock now", timeout=15)
    print("Generation, phrase restore, manual lock and unlock OK")
    click("Manage")
    click("Back up wallet")
    fill("Local password", "synthetic-pass1")
    fill("New backup password", "synthetic-backup1")
    fill("Repeat password", "synthetic-backup1")
    click("Save backup")
    picker = focus_picker("Save encrypted wallet backup")
    xd("key", "ctrl+a")
    xd("type", "--delay", "6",str(Path.home()/"test.mymfc"))
    accept_picker(picker, wid)
    find("Done", timeout=12)
    assert (Path.home()/"test.mymfc").stat().st_mode & 0o777 == 0o600
    print("Export OK")
    proc.terminate()
    proc.wait(timeout=5)
    time.sleep(.5)
    import os
    os.environ["XDG_DATA_HOME"]=str(Path.home()/"restore")
    proc, wid = launch(first=True)
    click("Restore from backup")
    click("Choose file")
    picker = focus_picker("Open encrypted wallet backup")
    xd("key", "ctrl+l")
    time.sleep(.4)
    xd("type", "--delay", "6",str(Path.home()/"test.mymfc"))
    time.sleep(.5)
    accept_picker(picker, wid)
    fill("Backup password", "synthetic-backup1")
    click("Verify backup")
    fill("New local password", "synthetic-pass2")
    fill("Repeat password", "synthetic-pass2")
    click("Restore account")
    find("Lock now", timeout=12)
    switch_away_and_back(wid)
    find("Lock now", timeout=15)
    click("Lock now")
    fill("Local password", "synthetic-pass2")
    click("Unlock view")
    find("Lock now", timeout=15)
    print("Restore and default unlocked view after focus change OK")

finally:
    if proc.poll() is None:
        proc.terminate()
    proc.wait(timeout=6)
PY
