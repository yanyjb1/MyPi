# Walking the drive and moving bytes both ways: one level of listings, uploads in parts, downloads by direct link.

import base64
import hashlib
import os

import httpx

import client as api

ROOT = "0"
PAGE = 100
PART_ATTEMPTS = 3


# ---- listings ----


# One folder's direct children, in the order the server returns them; nothing is walked further.
def children(road, parent=ROOT, size=PAGE):
    items, cursor = [], None
    while True:
        body = {"parent_fid": parent or ROOT, "sort": "updated_at:desc", "size": size}
        if cursor is not None:
            body["query_cursor"] = cursor
        data = road.open_api("POST", "/open/v1/file/list", body=body)
        batch = data.get("file_list") or []
        if not isinstance(batch, list):
            raise api.QuarkError("the listing came back in an unexpected shape")
        items.extend(shape(item) for item in batch)
        if data.get("last_page", True):
            return items
        cursor = data.get("next_query_cursor")
        if cursor in (None, ""):
            raise api.QuarkError("the listing ended without a last page and without a cursor")


# The two listings speak slightly different spellings; both become this one shape.
def shape(item):
    folder = str(item.get("file_type") or "") == "0"
    return {
        "fid": item.get("fid") or "",
        "name": item.get("filename") or item.get("file_name") or "",
        "folder": folder,
        "size": int(item.get("size") or 0),
        "updated_at": int(item.get("updated_at") or 0),
    }


# Resolve a path made of names; folders are created on the way when asked to be.
def path_of(road, path, create=False):
    current = ROOT
    for part in [piece for piece in str(path).strip("/").split("/") if piece]:
        found = next((item for item in children(road, current) if item["name"] == part), None)
        if found and found["folder"]:
            current = found["fid"]
        elif create:
            current = make_folder(road, current, part)
        else:
            raise api.QuarkError(f"there is no folder named {part} under {current}")
    return current


def make_folder(road, parent, name):
    data = road.open_api("POST", "/open/v1/dir", body={"dir_path": name, "pdir_fid": parent or ROOT})
    fid = data.get("fid") or ""
    if not fid:
        raise api.QuarkError(f"the folder {name} was not created")
    return fid


# ---- downloads ----


def download_url(road, fid):
    data = road.open_api("POST", "/open/v1/file/get_download_url", body={"fid": fid})
    url = data.get("download_url") or ""
    if not url:
        raise api.QuarkError("the server did not hand out a link for that file")
    return {"url": url, "size": int(data.get("size") or 0), "name": data.get("file_name") or ""}


# The link works only when the tokens ride along as a cookie, and only for a while.
def save(road, url, target):
    os.makedirs(os.path.dirname(os.path.abspath(target)), exist_ok=True)
    temporary = target + ".part"
    try:
        with httpx.Client(timeout=120.0, follow_redirects=True) as http:
            answer = http.stream("GET", url, headers=road.download_headers())
            with answer as stream, open(temporary, "wb") as out:
                if stream.status_code == 429:
                    raise api.QuarkError("the download was rate limited; try again later")
                if stream.status_code >= 400:
                    raise api.QuarkError(f"the download failed with HTTP {stream.status_code}")
                for chunk in stream.iter_bytes():
                    if chunk:
                        out.write(chunk)
        os.replace(temporary, target)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)


# ---- uploads ----


# The whole file goes up in parts the server sizes; a file the server already knows finishes before any part moves.
def upload(road, local, parent=ROOT, out=None):
    size = os.path.getsize(local)
    digest = _digests(local)
    pre = _pre(road, local, parent, size, digest)
    if pre.get("finish"):
        _say(out, f"{os.path.basename(local)} was already known to the server")
        return pre
    part_size = int(pre.get("part_size") or 0)
    if part_size <= 0:
        raise api.QuarkError("the server did not say how large each part should be")
    plan = _plan(size, part_size)
    tickets = _tickets(road, pre["task_id"], plan)
    etags = _send_parts(tickets, local, plan, size, out)
    return _finish(road, pre["task_id"], plan, etags)


def _digests(local):
    md5, sha1 = hashlib.md5(), hashlib.sha1()
    with open(local, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            md5.update(chunk)
            sha1.update(chunk)
    return {"md5": md5.hexdigest(), "sha1": sha1.hexdigest()}


# The seed1 half is keyed on this very request's signature, so the call is signed before the body is built.
def _pre(road, local, parent, size, digest):
    signing = road.manual_sign("POST", "/open/v1/file/upload_pre")
    with open(local, "rb") as f:
        proof = _proof(road, f, size, signing["token"])
    body = {
        "file_name": os.path.basename(local),
        "size": size,
        "pdir_fid": parent or ROOT,
        "md5": digest["md5"],
        "sha1": digest["sha1"],
        "same_path_reuse": True,
        "parallel_upload": True,
        **proof,
    }
    return road.open_api("POST", "/open/v1/file/upload_pre", body=body, manual=signing)


# The proof is what lets the server believe the client really holds the file: two seeds, two base64 slices of it.
def _proof(road, handle, size, token):
    seed1 = hashlib.md5(f"{road.user_id()}{token}".encode()).hexdigest()
    seed2 = hashlib.md5(str(size).encode()).hexdigest()
    return {
        "proof_version": "v1",
        "proof_seed1": seed1,
        "proof_seed2": seed2,
        "proof_code1": _slice(handle, seed1, size),
        "proof_code2": _slice(handle, seed2, size),
    }


# The seed names a place in the file by taking its first sixteen hex digits modulo the size.
def _slice(handle, seed, size):
    if size == 0:
        return ""
    start = int(seed[:16], 16) % size
    end = min(start + 8, size)
    handle.seek(start)
    return base64.b64encode(handle.read(end - start)).decode()


def _plan(size, part_size):
    parts, number, left = [], 1, size
    while left > 0:
        take = min(part_size, left)
        parts.append({"part_number": number, "part_size": take})
        left -= take
        number += 1
    return parts


def _tickets(road, task_id, plan):
    data = road.open_api("POST", "/open/v1/file/get_upload_urls", body={"task_id": task_id, "part_info_list": plan})
    tickets = data.get("upload_urls") or []
    if len(tickets) != len(plan):
        raise api.QuarkError("the server handed out a different number of part tickets than parts")
    return data


# Each part is a plain PUT to storage with the signature the server minted for that part alone.
def _send_parts(tickets, local, plan, size, out):
    common = tickets.get("common_headers") or {}
    etags, offset = [], 0
    with open(local, "rb") as f:
        for index, ticket in enumerate(tickets["upload_urls"]):
            f.seek(offset)
            payload = f.read(plan[index]["part_size"])
            etags.append(_put(ticket, common, payload))
            offset += plan[index]["part_size"]
            _say(out, f"part {index + 1}/{len(plan)}: {offset}/{size} bytes")
    return etags


def _put(ticket, common, payload):
    url = ticket.get("upload_url") or ""
    headers = {
        "Authorization": (ticket.get("signature_info") or {}).get("signature") or "",
        "X-Oss-Date": common.get("X-Oss-Date") or "",
        "X-Oss-Content-Sha256": common.get("X-Oss-Content-Sha256") or "",
        "Accept-Encoding": "gzip",
    }
    last = "no answer"
    for _ in range(PART_ATTEMPTS):
        try:
            with httpx.Client(timeout=300.0) as http:
                answer = http.put(url, content=payload, headers=headers)
            if answer.status_code == 200:
                return answer.headers.get("Etag") or answer.headers.get("ETag") or ""
            last = f"HTTP {answer.status_code}"
        except httpx.HTTPError as fault:
            last = str(fault)
    raise api.QuarkError(f"a part failed to upload: {last}")


def _finish(road, task_id, plan, etags):
    if len(plan) != len(etags):
        raise api.QuarkError("the parts and their tags do not line up")
    body = {
        "task_id": task_id,
        "part_info_list": [{**part, "etag": etags[index]} for index, part in enumerate(plan)],
    }
    data = road.open_api("POST", "/open/v1/file/upload_finish", body=body)
    if not data.get("finish"):
        raise api.QuarkError("the server did not accept the upload as complete")
    return data


def _say(out, line):
    if out:
        out(line)
