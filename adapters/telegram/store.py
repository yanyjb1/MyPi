# The one file this bot carries between runs: the token and the account it answers, and nothing else.

import json
import os

# What the file is called under the bridge's own configuration root.
FILE = "telegram-bridge.json"

# The two keys this bot owns. Every other key the file already held is left as it was found.
TOKEN = "token"
USER = "user"


# The root the bridge itself uses: `MYPI_CONFIG_DIR` when it is set, this platform's own directory otherwise.
def root():
    given = os.environ.get("MYPI_CONFIG_DIR")
    if given:
        return given
    if os.name == "nt":
        base = os.environ.get("APPDATA") or os.path.expanduser("~")
        return os.path.join(base, "mypi")
    base = os.environ.get("XDG_CONFIG_HOME") or os.path.join(os.path.expanduser("~"), ".config")
    return os.path.join(base, "mypi")


def path():
    return os.path.join(root(), FILE)


# Everything the file holds; a missing or unreadable one is an empty memory rather than a failure at boot.
def read():
    try:
        with open(path(), encoding="utf-8") as f:
            data = json.load(f)
    except (OSError, ValueError):
        return {}
    return data if isinstance(data, dict) else {}


# Write one key, the other one and anything else the file held left whole.
def put(key, value):
    if value is None:
        return
    data = read()
    if data.get(key) == value:
        return
    data[key] = value
    beside = path() + ".new"
    try:
        os.makedirs(root(), exist_ok=True)
        with open(beside, "w", encoding="utf-8") as f:
            json.dump(data, f, ensure_ascii=False, indent=2)
            f.write("\n")
        # The file carries a bot token: only this account may read it.
        if os.name != "nt":
            os.chmod(beside, 0o600)
        os.replace(beside, path())
    except OSError as e:
        print(f"cannot write {path()}: {e}", flush=True)