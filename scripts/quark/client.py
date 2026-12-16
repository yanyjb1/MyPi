# The single road every call travels: request signing, the device query, token refresh, and error mapping.

import hashlib
import time
import uuid

import httpx

import tokens

OPEN_API = "https://open-api-drive.quark.cn"
PAN_API = "https://drive-pc.quark.cn"
CLIENT_ID = "third_party_agent"
SIGN_KEY = "cf134812e2de4032bd1cb7c3727e84b3"
AGENT_ID = "mypi"

# Seconds shaved off the token lifetime so a call never starts on a token that dies mid-flight.
EXPIRY_MARGIN = 60


class QuarkError(RuntimeError):
    pass


def sign(method, path, stamp):
    raw = f"{method.upper()}&{path}&{stamp}&{SIGN_KEY}"
    return hashlib.sha256(raw.encode("utf-8")).hexdigest()


def stamp_now():
    return str(int(time.time() * 1000))


class Client:
    # `auth` is the json the token file holds: access_token, refresh_token, device_id, user_id, expires_at.
    # `anonymous` is for the handshake calls, which happen before there is any token to present.
    def __init__(self, auth=None, timeout=60.0, anonymous=False):
        self.auth = dict(auth if auth is not None else tokens.read())
        self.timeout = timeout
        self.anonymous = anonymous
        self._refreshed = False

    # ---- the two doors ----

    # The signed door: everything under /open and /agent, with the signature covering method and path.
    def open_api(self, method, path, *, query=None, body=None, manual=None):
        self._ensure_fresh()
        params = {"req_id": str(uuid.uuid4()), "access_token": self.auth.get("access_token", "")}
        if self.auth.get("device_id"):
            params["device_id"] = self.auth["device_id"]
        params.update(query or {})
        if manual:
            params["req_id"] = manual["req_id"]
        payload, status = self._call(method, OPEN_API + path, params, body, path, manual)
        if self._needs_auth(payload, status) and self.auth.get("refresh_token"):
            self.refresh()
            return self.open_api(method, path, query=query, body=body, manual=manual)
        return self._data(payload, status)

    # A caller that must know the signature before it calls, as the upload proof does, asks for one here.
    def manual_sign(self, method, path):
        stamp = stamp_now()
        return {"tm": stamp, "token": sign(method, path, stamp), "req_id": str(uuid.uuid4())}

    # The unsigned door: the share page still lives on the old web host and carries no signature.
    def pan_api(self, method, path, *, query=None, body=None):
        self._ensure_fresh()
        params = {"req_id": str(uuid.uuid4()), "access_token": self.auth.get("access_token", "")}
        if self.auth.get("device_id"):
            params["device_id"] = self.auth["device_id"]
        params.update({"pr": "ucpro", "fr": "third"})
        params.update(query or {})
        payload, status = self._call(method, PAN_API + path, params, body, None)
        if self._needs_auth(payload, status) and self.auth.get("refresh_token"):
            self.refresh()
            return self.pan_api(method, path, query=query, body=body)
        return self._pan_data(payload, status)

    def _call(self, method, url, params, body, sign_path, manual=None):
        headers = {"Accept": "application/json", "Content-Type": "application/json", "X-Agent-ID": AGENT_ID}
        if self.auth.get("access_token"):
            headers["Authorization"] = f"Bearer {self.auth['access_token']}"
        if sign_path:
            signing = manual or self.manual_sign(method, sign_path)
            headers["x-pan-client-id"] = CLIENT_ID
            headers["x-pan-tm"] = signing["tm"]
            headers["x-pan-token"] = signing["token"]
            headers["x-pan-token"] = signing["token"]
        with httpx.Client(timeout=self.timeout, follow_redirects=True) as http:
            response = http.request(method, url, params=params, json=body, headers=headers)
        try:
            payload = response.json()
        except ValueError:
            raise QuarkError(f"the server answered HTTP {response.status_code} without json") from None
        if not isinstance(payload, dict):
            raise QuarkError("the server answered json that is not an object")
        return payload, response.status_code

    # ---- tokens ----

    def _ensure_fresh(self):
        expires = float(self.auth.get("expires_at") or 0)
        if self.anonymous:
            return
        if not self.auth.get("access_token") or (expires and time.time() >= expires - EXPIRY_MARGIN):
            self.refresh()

    # One refresh per process is the rule: a rotated refresh token is single use, a second try only burns it.
    def refresh(self):
        if self._refreshed:
            raise QuarkError("the authorization is gone; run `login` again")
        if not self.auth.get("refresh_token"):
            raise QuarkError("no token is stored; run `login` first")
        self._refreshed = True
        payload, status = self._call(
            "POST",
            OPEN_API + "/agent/v1/oauth/access_token/rotate",
            {"req_id": str(uuid.uuid4())},
            {"refresh_token": self.auth["refresh_token"], "device_id": self.auth.get("device_id", "")},
            "/agent/v1/oauth/access_token/rotate",
        )
        data = self._data(payload, status)
        access = data.get("access_token") or ""
        refresh = data.get("refresh_token") or ""
        if not access or not refresh:
            raise QuarkError("the refresh did not return new tokens; run `login` again")
        self.store(access, refresh, expires_in=data.get("expires_in"))

    def store(self, access, refresh, *, expires_in=None, expires_at=None, device_id=None, user_id=None):
        self.auth["access_token"] = access
        self.auth["refresh_token"] = refresh
        if device_id is not None:
            self.auth["device_id"] = device_id
        if user_id is not None:
            self.auth["user_id"] = user_id
        if expires_at:
            self.auth["expires_at"] = float(expires_at) / 1000.0
        elif expires_in:
            self.auth["expires_at"] = time.time() + float(expires_in)
        tokens.write(self.auth)

    # ---- reading answers ----

    def _needs_auth(self, payload, status):
        if status == 401:
            return True
        text = "".join(str(payload.get(key) or "") for key in ("error_info", "agent_msg", "message", "msg"))
        return any(word in text for word in ("未授权", "未完成授权", "登录授权", "access_token"))

    def _data(self, payload, status):
        code = payload.get("status", 0)
        if status >= 400 or code not in (0, None):
            message = payload.get("agent_msg") or payload.get("error_info") or payload.get("message") or "failed"
            raise QuarkError(f"{message} (errno={payload.get('errno', code)})")
        data = payload.get("data")
        if isinstance(data, dict):
            return data
        if isinstance(data, list):
            return {"list": data}
        raise QuarkError("the answer carried no data")

    def _pan_data(self, payload, status):
        code = payload.get("code", 0)
        if status >= 400 or code not in (0, None):
            message = payload.get("message") or payload.get("msg") or "failed"
            raise QuarkError(f"{message} (code={code})")
        data = payload.get("data") or {}
        return data if isinstance(data, dict) else {}

    # ---- facts other modules ask for ----

    def user(self):
        return self.open_api("GET", "/open/v1/user/info")

    def user_id(self):
        known = self.auth.get("user_id")
        if known:
            return known
        found = self.user().get("user_id") or ""
        if found:
            self.store(self.auth["access_token"], self.auth["refresh_token"], user_id=found)
        return found

    # The download host wants the tokens as a cookie, not a bearer header.
    def download_headers(self):
        return {"Cookie": f"x_pan_client_id={CLIENT_ID};x_pan_access_token={self.auth.get('access_token', '')}"}
