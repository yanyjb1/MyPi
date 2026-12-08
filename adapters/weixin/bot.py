# The Weixin iLink API: long-poll in, text and media out, uploads encrypted to the CDN.

import base64
import hashlib
import http.client
import json
import os
import queue
import secrets
import socket
import threading
import time
import urllib.error
import urllib.parse
import urllib.request
from contextlib import suppress

import media

# The most characters one text message carries before it is cut; Weixin takes no edit, so long prose is several.
LIMIT = 1800

# The client version the server reads back as 0x00MMNNPP, and the protocol version sent as channel_version.
CLIENT_VERSION = (2 << 16) | (4 << 8) | 6
CHANNEL_VERSION = "2.4.6"
BOT_AGENT = "MyPi/0.1.0"

# How long a regular call waits, and how long a long poll may be held by the server.
CALL_TIMEOUT = 15
LONG_POLL = 35

# A stale token (errcode -14): the one pause the server asks for, an hour before trying again.
STALE = -14
STALE_PAUSE = 3600

# Media types the upload endpoint takes.
IMAGE = 1
VIDEO = 2
FILE = 3


class BotError(Exception):
    pass


class Gone(BotError):
    # The server refused the token or the message itself: no amount of waiting makes it acceptable.
    pass


class StaleToken(BotError):
    # The server says this token has gone stale; the caller pauses and tries again.
    pass


def random_uin():
    # X-WECHAT-UIN: base64 of a random uint32 written as decimal text.
    return base64.b64encode(str(secrets.randbits(32)).encode()).decode()


class Link:
    # One kept connection, reopened at the first sign of trouble: a TLS handshake per call costs more than the call.
    def __init__(self, host, timeout):
        self.host = host
        self.timeout = timeout
        self.lock = threading.Lock()
        self.conn = None

    def shut(self):
        conn, self.conn = self.conn, None
        if conn is not None:
            with suppress(Exception):
                conn.close()

    # The answer's status, its bytes and its headers, on a connection kept for the next call.
    def send(self, method, path, body, headers, timeout):
        with self.lock:
            for attempt in (0, 1):
                if self.conn is None:
                    self.conn = http.client.HTTPSConnection(self.host, timeout=timeout)
                try:
                    if self.conn.sock is not None:
                        self.conn.sock.settimeout(timeout)
                    else:
                        self.conn.timeout = timeout
                    self.conn.request(method, path, body=body, headers=headers)
                    with self.conn.getresponse() as res:
                        return res.status, res.read(), dict(res.getheaders())
                except (socket.timeout, TimeoutError):  # a read that ran out already cost the caller its whole wait: one more would cost it twice
                    self.shut()
                    raise
                except Exception:  # a connection the far end dropped is a call to make again on a new one
                    self.shut()
                    if attempt:
                        raise


class Weixin:
    # One bot: the token that authorises every call, the base address it talks to, and the poll cursor.
    def __init__(self, token, base_url, cdn_base_url):
        self.token = token
        self.base = base_url.rstrip("/") + "/"
        self.cdn = cdn_base_url.rstrip("/")
        self.cursor = ""
        # The typing ticket per user, kept until it goes stale: user -> (ticket, at).
        self.tickets = {}
        parts = urllib.parse.urlsplit(self.base)
        self.host = parts.netloc
        self.prefix = parts.path
        # Two kept connections: a long poll holds one for half a minute, and a message must never queue behind it.
        self.fast = Link(self.host, CALL_TIMEOUT)
        self.slow = Link(self.host, LONG_POLL + 30)
        # How long the next long poll is held: the server's own suggestion once it makes one, this until then.
        self.wait = LONG_POLL
        # Typing has a connection and a thread of its own, so it never holds up the stream a session is read on.
        self._typing = queue.Queue()
        threading.Thread(target=self._typing_loop, name="typing", daemon=True).start()

    # The headers every authenticated call carries.
    def _headers(self):
        return {
            "content-type": "application/json",
            "AuthorizationType": "ilink_bot_token",
            "Authorization": f"Bearer {self.token}",
            "X-WECHAT-UIN": random_uin(),
            "iLink-App-Id": "bot",
            "iLink-App-ClientVersion": str(CLIENT_VERSION),
        }

    # The metadata the server identifies this client by, attached to every body.
    @staticmethod
    def _base_info():
        return {"channel_version": CHANNEL_VERSION, "bot_agent": BOT_AGENT}

    def _post(self, endpoint, payload, timeout=CALL_TIMEOUT):
        body = dict(payload)
        body.setdefault("base_info", self._base_info())
        data = json.dumps(body, ensure_ascii=False).encode()
        return self._send("POST", endpoint, data, timeout, self.fast)

    def _send(self, method, endpoint, data, timeout, link):
        path = self.prefix + endpoint
        try:
            status, raw, _ = link.send(method, path, data, self._headers(), timeout)
        except Exception as e:  # noqa: BLE001 - any failure of the wire is a call that failed, not a bot that died
            raise BotError(str(e))
        if status != 200:
            raise BotError(f"{endpoint} answered {status}")
        if not raw.strip():
            return {}
        try:
            return json.loads(raw)
        except ValueError:
            raise BotError(f"{endpoint} answered something unreadable")

    # Say this client is up, which is also the one call that proves the token good.
    def me(self):
        answer = self._post("ilink/bot/msg/notifystart", {})
        self._check(answer, "notifyStart", fatal=True)

    def stop(self):
        with suppress(BotError):
            self._post("ilink/bot/msg/notifystop", {})

    @staticmethod
    def _check(answer, label, fatal=False):
        # A non-zero ret or errcode is a refusal; -14 is a stale token the caller pauses on.
        ret = answer.get("ret")
        errcode = answer.get("errcode")
        bad = (ret is not None and ret != 0) or (errcode is not None and errcode != 0)
        if not bad:
            return
        code = errcode if errcode not in (None, 0) else ret
        text = answer.get("errmsg") or f"{label} ret={ret} errcode={errcode}"
        if code == STALE:
            raise StaleToken(text)
        if fatal or label == "sendMessage":
            raise Gone(text)
        raise BotError(text)

    def poll(self):
        # One long-poll of inbound messages; the server holds it until something arrives.
        endpoint = "ilink/bot/getupdates"
        data = json.dumps({"get_updates_buf": self.cursor, "base_info": self._base_info()}, ensure_ascii=False).encode()
        try:
            status, raw, _ = self.slow.send("POST", self.prefix + endpoint, data, self._headers(), self.wait + 30)
        except (socket.timeout, TimeoutError):  # a poll held past its wait ran out: the loop asks again at once
            return []
        except Exception as e:  # noqa: BLE001 - a dropped long poll is a poll to make again
            raise BotError(str(e))
        # A held request that ran out is an empty answer, not a failure: the loop simply asks again.
        if status != 200:
            raise BotError(f"{endpoint} answered {status}")
        if not raw.strip():
            return []
        try:
            answer = json.loads(raw)
        except ValueError:
            raise BotError(f"{endpoint} answered something unreadable")
        self._check(answer, "getUpdates")
        # Only a nonempty cursor is a bookmark: an empty one says nothing advanced, never that the session reset.
        cursor = answer.get("get_updates_buf")
        if cursor:
            self.cursor = cursor
        # The server names how long it wants the next poll held, in milliseconds; until it does, the last word stands.
        suggested = answer.get("longpolling_timeout_ms")
        if isinstance(suggested, (int, float)) and suggested > 0:
            self.wait = suggested / 1000.0
        return answer.get("msgs") or []

    def send(self, to, text, context_token, run_id=None):
        # One body of words, cut where Weixin accepts each piece.
        sent = 0
        for piece in split(text, LIMIT):
            self._send_text(to, piece, context_token, run_id)
            sent += 1
        return sent

    def _send_text(self, to, piece, context_token, run_id=None):
        msg = {
            "from_user_id": "",
            "to_user_id": to,
            "client_id": secrets.token_hex(16),
            "message_type": 2,
            "message_state": 2,
            "item_list": [{"type": 1, "text_item": {"text": piece}}],
        }
        if context_token:
            msg["context_token"] = context_token
        # Echoing the run the phone's message opened is what binds this reply to it instead of leaving it a cold push.
        if run_id:
            msg["run_id"] = run_id
        answer = self._post("ilink/bot/sendmessage", {"msg": msg})
        self._check(answer, "sendMessage")

    # The typing indicator is queued, never waited on: a phone reading a slow "typing" must not hold the round.
    def typing(self, to, context_token, status=1):
        if to:
            self._typing.put((to, context_token, status))

    def _typing_loop(self):
        link = Link(self.host, CALL_TIMEOUT)
        while True:
            to, context_token, status = self._typing.get()
            # Only the newest request matters: a backlog of them would say nothing a person can see.
            with suppress(queue.Empty):
                while True:
                    to, context_token, status = self._typing.get_nowait()
            try:
                ticket = self._ticket(link, to, context_token)
                if not ticket:
                    continue
                body = json.dumps(
                    {"ilink_user_id": to, "typing_ticket": ticket, "status": status, "base_info": self._base_info()},
                    ensure_ascii=False,
                ).encode()
                link.send("POST", self.prefix + "ilink/bot/sendtyping", body, self._headers(), CALL_TIMEOUT)
            except Exception:  # noqa: BLE001 - a typing indicator that failed is not worth a log line or a retry
                link.shut()

    def _ticket(self, link, to, context_token):
        cached = self.tickets.get(to)
        if cached and time.time() - cached[1] < 600:
            return cached[0]
        body = json.dumps(
            {"ilink_user_id": to, "context_token": context_token, "base_info": self._base_info()},
            ensure_ascii=False,
        ).encode()
        status, raw, _ = link.send("POST", self.prefix + "ilink/bot/getconfig", body, self._headers(), CALL_TIMEOUT)
        if status != 200 or not raw.strip():
            return None
        ticket = json.loads(raw).get("typing_ticket")
        if ticket:
            self.tickets[to] = (ticket, time.time())
        return ticket

    # The bytes of one media object, decrypted from the CDN.
    def download(self, media_ref, key_text, hex_key=False):
        url = media_ref.get("full_url")
        if not url:
            param = media_ref.get("encrypt_query_param")
            if not param:
                raise BotError("media has no download address")
            url = f"{self.cdn}/download?encrypted_query_param={urllib.parse.quote(param)}"
        key = bytes.fromhex(key_text) if hex_key else media.parse_key(key_text)
        if key is None:
            raise BotError("media key is unreadable")
        try:
            with urllib.request.urlopen(url, timeout=CALL_TIMEOUT * 4) as res:
                ciphertext = res.read()
        except (urllib.error.URLError, OSError) as e:
            raise BotError(str(e))
        try:
            return media.decrypt(ciphertext, key)
        except ValueError as e:
            raise BotError(f"decrypt failed: {e}")

    # The image or file an inbound item carries, decrypted: its bytes, kind and the facts a phone reads.
    def fetch_item(self, item):
        kind = item.get("type")
        if kind == 2:
            image = item.get("image_item") or {}
            ref = image.get("media") or {}
            if not ref.get("encrypt_query_param") and not ref.get("full_url"):
                return None
            if image.get("aeskey"):
                data = self.download(ref, image["aeskey"], hex_key=True)
            else:
                data = self.download(ref, ref.get("aes_key"))
            return {"kind": "image", "data": data, "width": image.get("thumb_width") or 0, "height": image.get("thumb_height") or 0}
        if kind == 4:
            file_item = item.get("file_item") or {}
            ref = file_item.get("media") or {}
            if not ref.get("encrypt_query_param") and not ref.get("full_url"):
                return None
            data = self.download(ref, ref.get("aes_key"))
            return {"kind": "file", "data": data, "name": file_item.get("file_name") or "file", "length": int(file_item.get("len") or len(data))}
        return None

    # Upload one file to the CDN, encrypted, and answer the reference a message carries.
    def _upload(self, path, media_type, to):
        with open(path, "rb") as f:
            plaintext = f.read()
        rawsize = len(plaintext)
        rawfilemd5 = hashlib.md5(plaintext).hexdigest()
        filesize = media.padded_size(rawsize)
        filekey = secrets.token_hex(16)
        aeskey = secrets.token_bytes(16)
        answer = self._post(
            "ilink/bot/getuploadurl",
            {
                "filekey": filekey,
                "media_type": media_type,
                "to_user_id": to,
                "rawsize": rawsize,
                "rawfilemd5": rawfilemd5,
                "filesize": filesize,
                "no_need_thumb": True,
                "aeskey": aeskey.hex(),
            },
        )
        url = (answer.get("upload_full_url") or "").strip()
        if not url:
            param = answer.get("upload_param")
            if not param:
                raise BotError("getUploadUrl returned no upload address")
            url = f"{self.cdn}/upload?encrypted_query_param={urllib.parse.quote(param)}&filekey={urllib.parse.quote(filekey)}"
        ciphertext = media.encrypt(plaintext, aeskey)
        request = urllib.request.Request(url, data=ciphertext, method="POST", headers={"content-type": "application/octet-stream"})
        try:
            with urllib.request.urlopen(request, timeout=CALL_TIMEOUT * 4) as res:
                download_param = res.headers.get("x-encrypted-param")
        except urllib.error.HTTPError as e:
            raise BotError(f"CDN upload answered {e.code}")
        except (urllib.error.URLError, OSError) as e:
            raise BotError(str(e))
        if not download_param:
            raise BotError("CDN upload named no download parameter")
        return {
            "media": {"encrypt_query_param": download_param, "aes_key": base64.b64encode(aeskey).decode(), "encrypt_type": 1},
            "filesize_cipher": filesize,
            "rawsize": rawsize,
        }

    def send_image(self, to, path, caption, context_token, run_id=None):
        if caption:
            self.send(to, caption, context_token, run_id)
        uploaded = self._upload(path, IMAGE, to)
        item = {"type": 2, "image_item": {"media": uploaded["media"], "mid_size": uploaded["filesize_cipher"]}}
        self._send_item(to, item, context_token, run_id)

    def send_file(self, to, path, caption, context_token, run_id=None):
        if caption:
            self.send(to, caption, context_token, run_id)
        uploaded = self._upload(path, FILE, to)
        name = os.path.basename(path)
        item = {"type": 4, "file_item": {"media": uploaded["media"], "file_name": name, "len": str(uploaded["rawsize"])}}
        self._send_item(to, item, context_token, run_id)

    def _send_item(self, to, item, context_token, run_id=None):
        msg = {
            "from_user_id": "",
            "to_user_id": to,
            "client_id": secrets.token_hex(16),
            "message_type": 2,
            "message_state": 2,
            "item_list": [item],
        }
        if context_token:
            msg["context_token"] = context_token
        if run_id:
            msg["run_id"] = run_id
        answer = self._post("ilink/bot/sendmessage", {"msg": msg})
        self._check(answer, "sendMessage")


# How long the sender waits before trying a message again, and the longest it ever waits.
RETRY = 2
RETRY_CAP = 30


class Outbox:
    # One queue and one thread: a message leaves in the order it was written, and a send the wire refused is tried again.
    def __init__(self, bot):
        self.bot = bot
        self.lines = queue.Queue()
        threading.Thread(target=self.run, name="outbox", daemon=True).start()

    def put(self, to, text, context_token, run_id=None):
        if not to:
            return
        for piece in split(text, LIMIT):
            self.lines.put((to, piece, context_token, run_id))

    def run(self):
        while True:
            to, text, context_token, run_id = self.lines.get()
            patience = RETRY
            while True:
                try:
                    self.bot._send_text(to, text, context_token, run_id)
                except Gone as e:
                    print(f"{time.strftime('%H:%M:%S')} send refused, dropped: {e}", flush=True)
                    break
                except BotError as e:
                    print(f"{time.strftime('%H:%M:%S')} send failed, trying in {patience}s: {e}", flush=True)
                    time.sleep(patience)
                    patience = min(patience * 2, RETRY_CAP)
                    continue
                break


def split(text, limit=LIMIT):
    # One long body into messages Weixin accepts, cut at a paragraph or a line where one fits.
    text = (text or "").strip()
    if not text:
        return []
    if len(text) <= limit:
        return [text]
    pieces = []
    held = ""
    for paragraph in text.split("\n\n"):
        while len(paragraph) > limit:
            head, paragraph = paragraph[:limit], paragraph[limit:]
            if held:
                pieces.append(held)
                held = ""
            pieces.append(head)
        candidate = paragraph if not held else held + "\n\n" + paragraph
        if len(candidate) <= limit:
            held = candidate
        else:
            pieces.append(held)
            held = paragraph
    if held:
        pieces.append(held)
    return pieces