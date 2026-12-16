# The authorization carried between runs: one json file beside the code, readable by this account only.

import json
import os

FILE = "token.txt"


def path():
    return os.path.join(os.path.dirname(os.path.abspath(__file__)), FILE)


# A missing or damaged file is an empty authorization, not a failure at boot.
def read():
    try:
        with open(path(), encoding="utf-8") as f:
            data = json.load(f)
    except (OSError, ValueError):
        return {}
    return data if isinstance(data, dict) else {}


# The file holds live tokens: written aside then renamed, so a crash never leaves half of it.
def write(auth):
    beside = path() + ".new"
    with open(beside, "w", encoding="utf-8") as f:
        json.dump(auth, f, ensure_ascii=False, indent=2)
        f.write("\n")
    if os.name != "nt":
        os.chmod(beside, 0o600)
    os.replace(beside, path())


def clear():
    try:
        os.unlink(path())
    except FileNotFoundError:
        pass
