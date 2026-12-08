# Attachments: the pictures and files a phone sends, landed in the temp dir, and the line that tells the model where.

import os
import tempfile

import media
import words
from show import size

# The one directory attachments land in, under the system temp dir: a path in an old notice stays readable.
INBOX = "mypi-weixin"

# What a phone sends that this bot does not take: its caption must not pass for words the user wrote alone.
OTHERS = {3: "voice", 5: "video"}

# The item shapes this bot does read: an image, or a file.
TAKEN = (2, 4)


class Item:
    # One received attachment: where it landed, what it is, and the facts the model cannot see for itself.
    def __init__(self, path, kind, name, length, width=0, height=0):
        self.path = path
        self.kind = kind
        self.name = name
        self.length = length
        self.width = width
        self.height = height


# The kind of attachment this message carries that is not taken, or None.
def untaken(items):
    for item in items or []:
        kind = OTHERS.get(item.get("type"))
        if kind:
            return kind
    return None


# The first picture or file this message carries, already decrypted to this machine; None for a message that is only words.
def receive(bot, items):
    for item in items or []:
        if item.get("type") not in TAKEN:
            continue
        found = bot.fetch_item(item)
        if found is None:
            continue
        if found["kind"] == "image":
            ext = media.image_extension(found["data"])
            name = f"image-{item.get('msg_id') or 'x'}{ext}"
            return save(name, found["data"], "photo", int(found.get("width") or 0), int(found.get("height") or 0))
        name = f"{item.get('msg_id') or 'x'}-{safe(found.get('name'))}"
        return save(name, found["data"], "document")
    return None


# The line the model reads once the file is here: what it is, where it is, and the command that sends one back.
def note(item, script):
    if item.kind == "photo":
        said = words.t("attach_photo", size=f"{item.width}×{item.height}", bytes=size(item.length), path=item.path)
    else:
        said = words.t("attach_file", name=item.name, bytes=size(item.length), path=item.path)
    return said + "\n" + words.t("attach_send", script=script)


# The inbox, made once and left: every notice names a path that outlives this process.
def inbox():
    where = os.path.join(tempfile.gettempdir(), INBOX)
    os.makedirs(where, exist_ok=True)
    return where


def save(name, data, kind, width=0, height=0):
    path = os.path.join(inbox(), name)
    with open(path, "wb") as f:
        f.write(data)
    return Item(path, kind, name, len(data), width, height)


# One file name, kept whole but for what a path may not carry.
def safe(name):
    base = os.path.basename((name or "").replace("\\", "/")).strip().lstrip(".")
    return base or "file"
