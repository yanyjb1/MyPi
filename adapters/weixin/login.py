# The QR login: scan a code in Weixin, and the backend hands back the token this bot runs on.

import json
import time
import urllib.error
import urllib.parse
import urllib.request

import bot as apibot
import qr
import store
import words

# The QR endpoints answer on this fixed host, whatever the account's own backend later is.
FIXED = "https://ilinkai.weixin.qq.com"

# How long the whole scan may take, and how many times an expired code is replaced.
PATIENCE = 480
REFRESHES = 3

# The statuses that ask for the phone's digits.
def needs_pin(status):
    return "need_verifycode" in (status or "")


def _headers(content=False):
    # The application headers every QR call carries; no bot token exists yet, so no Authorization.
    headers = {"iLink-App-Id": "bot", "iLink-App-ClientVersion": str(apibot.CLIENT_VERSION)}
    if content:
        headers["content-type"] = "application/json"
    return headers


def _post(url, body):
    data = json.dumps(body).encode()
    request = urllib.request.Request(url, data=data, method="POST", headers=_headers(True))
    with urllib.request.urlopen(request, timeout=apibot.CALL_TIMEOUT) as res:
        return json.loads(res.read() or b"{}")


def _get(url, timeout=apibot.LONG_POLL):
    # A long poll: a timeout or a dropped wire is the `wait` state, not a failure.
    request = urllib.request.Request(url, method="GET", headers=_headers())
    try:
        with urllib.request.urlopen(request, timeout=timeout) as res:
            return json.loads(res.read() or b"{}")
    except (urllib.error.URLError, OSError):
        return {"status": "wait"}


def _new_code():
    # One bind code: the value the status poll takes, and the link the phone scans.
    return _post(FIXED + "/ilink/bot/get_bot_qrcode?bot_type=3", {"local_token_list": []})


def _show(picture):
    print(words.t("login_scan"))
    try:
        qr.show(picture, "M")
    except ValueError:
        qr.show(picture, "L")


def run_login(state):
    # Scan once; on success the token, backend and pairing are written and the token is returned.
    print(words.t("login_intro"))
    code = _new_code()
    qrcode = code.get("qrcode")
    picture = code.get("qrcode_img_content")
    if not qrcode or not picture:
        raise SystemExit(words.t("login_failed", reason="the backend sent no code"))
    _show(picture)
    base = FIXED
    pending = None
    refreshes = 0
    deadline = time.time() + PATIENCE
    while time.time() < deadline:
        endpoint = base + "/ilink/bot/get_qrcode_status?qrcode=" + urllib.parse.quote(qrcode)
        if pending:
            endpoint += "&verify_code=" + urllib.parse.quote(pending)
        answer = _get(endpoint)
        status = answer.get("status") or "wait"
        if needs_pin(status):
            pending = input(words.t("login_pin")).strip()
            continue
        if status == "scaned":
            pending = None
            print(words.t("login_scanned"))
            continue
        if status == "scaned_but_redirect":
            host = answer.get("redirect_host")
            if host:
                base = "https://" + host
            continue
        if status in ("expired", "verify_code_blocked"):
            pending = None
            refreshes += 1
            if refreshes > REFRESHES:
                raise SystemExit(words.t("login_expired"))
            print(words.t("login_refresh"))
            code = _new_code()
            qrcode = code.get("qrcode")
            picture = code.get("qrcode_img_content")
            if not qrcode or not picture:
                raise SystemExit(words.t("login_failed", reason="the backend sent no code"))
            _show(picture)
            continue
        if status == "binded_redirect":
            raise SystemExit(words.t("login_already"))
        if status == "confirmed":
            token = answer.get("bot_token")
            if not token:
                raise SystemExit(words.t("login_failed", reason="no token in the answer"))
            return _save(state, token, answer)
        time.sleep(1)
    raise SystemExit(words.t("login_timeout"))


def _save(state, token, answer):
    # The three facts the backend hands back, written where the next boot reads them.
    state.bot_token = token
    baseurl = (answer.get("baseurl") or "").strip()
    if baseurl:
        state.base = baseurl
        store.put(store.BASE, baseurl)
    user = answer.get("ilink_user_id")
    if user:
        state.user = user
    print(words.t("login_linked"))
    return token
