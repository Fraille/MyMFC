#!/usr/bin/env bash
# Exercise the extracted Linux package with a disposable profile and private X server.
# Uses the same public test address as wallet.rs. No local accounts, signing or mining.
set -euo pipefail
if [[ $EUID == 0 || $# != 1 ]]; then
  echo "Run as an ordinary user: bash tests/linux-ui.sh path/to/MyMFC_amd64.deb" >&2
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
    print(
        [
            (n.get_role_name(), n.get_name()[:42])
            for n in nodes(a.get_desktop(0))
            if n.get_name()
        ][:55]
    )
    raise AssertionError(name)


def xd(*args):
    return subprocess.check_output(["xdotool", *args], text=True).strip()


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


def launch():
    proc = subprocess.Popen([sys.argv[1]], stdin=subprocess.DEVNULL)
    find("My wallet", "button", timeout=12)
    wid = xd(
        "search", "--onlyvisible", "--pid", str(proc.pid), "--name", "MyMFC for MFCoin"
    ).splitlines()[0]
    xd("windowfocus", wid)
    return proc, wid


proc, wid = launch()
try:
    find("No wallets yet", "heading")
    time.sleep(1)
    shot("initial")
    profile = Path.home() / ".local/share/com.fraille.mymfc"
    assert (profile.stat().st_mode & 0o777) == 0o700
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
except Exception:
    shot("error")
    raise
finally:
    if proc.poll() is None:
        proc.terminate()
    proc.wait(timeout=6)
PY
