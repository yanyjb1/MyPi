# The one-time handshake: ask the server for a page, let the user authorize in a browser, then exchange the code for tokens.

import time
import uuid

import client as api
import tokens

DEVICE_NAME = "mypi on this machine"
WORK_DIR = "mypi"
POLL_INTERVAL = 2
POLL_TIMEOUT = 300

# Statuses that end the wait: one is the code, the rest close the door.
DONE = "success"
CLOSED = ("expired", "cancelled", "denied")


def run(timeout=POLL_TIMEOUT, out=print):
    road = api.Client(anonymous=True)
    identity = _identity(road)
    page = road.open_api(
        "POST",
        "/agent/v1/get_authorize_page_url",
        body={
            **identity,
            "client_id": api.CLIENT_ID,
            "is_cloud_agent": "false",
            "is_unsure_agent": "true",
        },
    )
    url = page.get("authorize_page_url") or ""
    page_code = page.get("page_code") or ""
    if not url or not page_code:
        raise api.QuarkError("the server refused to hand out an authorization page")
    out(_scannable(url, page, identity))
    out("open the link above in a browser, confirm, and come back; waiting...")
    code = _wait(road, page_code, timeout, out)
    return _exchange(road, code, identity)


# The page comes back without the fields the browser expects to see; they are added here.
def _scannable(url, page, identity):
    from urllib.parse import parse_qsl, urlencode, urlsplit, urlunsplit

    parts = urlsplit(url)
    query = dict(parse_qsl(parts.query, keep_blank_values=True))
    query.update(
        {
            "client_id": api.CLIENT_ID,
            "scope": "clouddrive.base`clouddrive.netdisk",
            "redirect_uri": "",
            "client_device_id": identity["client_device_id"],
            "device_name": identity["device_name"],
            "agent_id": identity["agent_id"],
        }
    )
    if page.get("device_id") and "device_id" not in query:
        query["device_id"] = page["device_id"]
    return urlunsplit(parts._replace(query=urlencode(query)))


def _identity(road):
    remembered = tokens.read()
    device = remembered.get("client_device_id") or uuid.uuid4().hex
    return {
        "client_device_id": device,
        "device_name": DEVICE_NAME,
        "agent_id": api.AGENT_ID,
        "work_dir": WORK_DIR,
    }


def _wait(road, page_code, timeout, out):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        answer = _poll(road, page_code)
        state = answer.get("status") or ""
        if state == DONE and answer.get("agent_auth_code"):
            return answer["agent_auth_code"]
        if state in CLOSED:
            raise api.QuarkError(f"the authorization page ended as {state}; run `login` again")
        time.sleep(POLL_INTERVAL)
    raise api.QuarkError("the authorization page timed out; run `login` again")


# A poll that fails outright is not the same as the user not being done yet, so it is retried, not raised.
def _poll(road, page_code):
    try:
        return road.open_api("GET", "/agent/v1/oauth/get_aac_by_pagecode", query={"page_code": page_code})
    except api.QuarkError:
        return {}


def _exchange(road, code, identity):
    data = road.open_api(
        "GET",
        "/agent/v1/oauth/agent_auth_code",
        query={**identity, "agent_auth_code": code},
    )
    access = data.get("access_token") or ""
    refresh = data.get("refresh_token") or ""
    if not access or not refresh:
        raise api.QuarkError("the authorization went through but no tokens came back")
    road.store(
        access,
        refresh,
        expires_at=data.get("access_token_expires_at"),
        device_id=data.get("device_id") or "",
        user_id=data.get("user_id") or "",
    )
    return road.auth


# A code the user copied out of the browser closes the same door without the page.
def from_code(code, out=print):
    road = api.Client(anonymous=True)
    return _exchange(road, code, _identity(road))
