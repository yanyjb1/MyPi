# Sharing out and taking in: a link for your own file, and a stranger's link folded into your drive.

import time

import client as api
import files

PAGE = 100
POLL_INTERVAL = 1.0
POLL_TIMEOUT = 15 * 60
DONE = 2
GATEWAY_NOISE = "10001"


# Make a link of the kind asked for: url_type 1 is open to anyone, 2 asks for the passcode.
def create(road, fids, title, url_type=1, passcode="", expired_type=1):
    if not fids or "0" in fids:
        raise api.QuarkError("the root itself cannot be shared; name a file or a folder inside it")
    body = {"fid_list": list(fids), "title": title, "url_type": url_type, "expired_type": expired_type}
    if passcode:
        body["passcode"] = passcode
    data = road.open_api("POST", "/agent/v1/share/create", body=body)
    if not data.get("share_url") and data.get("task_id"):
        data = {**data, **wait(road, data["task_id"])}
    if not data.get("share_url"):
        raise api.QuarkError("the server made no link")
    return {
        "url": data.get("share_url") or "",
        "passcode": data.get("passcode") or data.get("pwd") or "",
        "share_id": data.get("share_id") or "",
        "pwd_id": data.get("pwd_id") or "",
    }


# A share link is a url and possibly a code; the id inside it is what the api wants.
def split(url):
    tail = str(url).strip().rstrip("/").split("/")[-1]
    if not tail:
        raise api.QuarkError("that string holds no share id")
    return tail


# Open a stranger's link far enough to see what is in it and to learn the token a transfer needs.
def open_link(road, pwd_id, passcode=""):
    data = road.pan_api(
        "POST",
        "/1/clouddrive/share/sharepage/v2/detail",
        body={"pwd_id": pwd_id, "passcode": passcode or "", "page": 1, "size": PAGE, "force": 0},
    )
    token = data.get("token_info") or {}
    stoken = token.get("stoken") or ""
    if not stoken:
        raise api.QuarkError("the link did not open; the code may be wrong or the link gone")
    return {"stoken": stoken, "title": token.get("title") or "", "files": entries(data)}


# The share listing also carries a per-file token, which a transfer of chosen entries has to hand back.
def entries(data):
    listing = data.get("list") or (data.get("detail_info") or {}).get("list") or []
    return [{**files.shape(item), "share_token": item.get("share_fid_token") or ""} for item in listing]


# Fold the whole link, or only the named entries, into one folder of your own drive.
def save_as(road, pwd_id, stoken, dest, fids=None, fids_tokens=None):
    body = {"pwd_id": pwd_id, "stoken": stoken, "to_pdir_fid": dest or files.ROOT}
    if fids:
        body["fid_list"] = list(fids)
        body["fid_token_list"] = list(fids_tokens or [])
        body["save_all"] = False
    else:
        body["save_all"] = True
    data = road.open_api("POST", "/open/v1/share/saveas", body=body)
    task = data.get("task_id") or ""
    if not task:
        raise api.QuarkError("the server accepted the transfer but named no task")
    done = wait(road, task)
    found = done.get("save_as") or {}
    return found.get("save_as_top_fids") or done.get("save_as_top_fids") or []


# A transfer and a link both finish on the server's own schedule; status 2 is the only finished state.
def wait(road, task_id):
    deadline = time.monotonic() + POLL_TIMEOUT
    noise = 0
    while True:
        try:
            data = road.open_api("GET", "/open/v1/file/query_task", query={"task_id": task_id})
        except api.QuarkError as fault:
            if GATEWAY_NOISE in str(fault) and noise < 5:
                noise += 1
                time.sleep(POLL_INTERVAL)
                continue
            raise
        noise = 0
        state = data.get("status")
        if state == DONE:
            return data
        if state not in (0, 1, None):
            raise api.QuarkError(f"the server gave up on that task, status={state}")
        if time.monotonic() >= deadline:
            raise api.QuarkError("waiting for the task ran out of time")
        time.sleep(POLL_INTERVAL)
