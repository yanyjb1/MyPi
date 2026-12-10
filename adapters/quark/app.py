# The command line: one verb per thing a caller wants done with the drive, and one json answer per verb.

import argparse
import json
import os
import sys

import client as api
import files
import login
import share
import tokens


def main(argv):
    parser = argparse.ArgumentParser(prog="quark", description="A quark drive client for mypi.")
    verbs = parser.add_subparsers(dest="cmd", required=True)

    enter = verbs.add_parser("login", help="authorize this machine in a browser")
    enter.add_argument("--code", metavar="CODE", help="finish with a code copied out of the browser instead")
    enter.add_argument("--timeout", type=int, default=login.POLL_TIMEOUT, metavar="SECONDS")
    verbs.add_parser("whoami", help="which account this machine is authorized as")
    verbs.add_parser("logout", help="forget the authorization held on this machine")

    listing = verbs.add_parser("ls", help="one folder's direct children")
    listing.add_argument("folder", nargs="?", default="", metavar="PATH", help="a path of names, empty for the top")
    listing.add_argument("--fid", metavar="FID", help="name the folder by id instead of by path")

    taking = verbs.add_parser("download", help="save one file of the drive here")
    taking.add_argument("fid", metavar="FID")
    taking.add_argument("target", nargs="?", metavar="PATH", help="where to write it; a folder keeps the server's name")
    taking.add_argument("--url", action="store_true", help="print the direct link instead of saving")

    giving = verbs.add_parser("upload", help="send one local file into a folder of the drive")
    giving.add_argument("local", metavar="PATH")
    giving.add_argument("--folder", default="", metavar="PATH", help="a path of names, empty for the top")
    giving.add_argument("--create", action="store_true", help="make the folder if it does not exist")

    making = verbs.add_parser("mkdir", help="make a folder inside another")
    making.add_argument("parent", metavar="FID")
    making.add_argument("name", metavar="NAME")

    linking = verbs.add_parser("share", help="make a link for a file or folder of yours")
    linking.add_argument("fids", nargs="+", metavar="FID")
    linking.add_argument("--title", default="shared from mypi", metavar="TEXT")
    linking.add_argument("--passcode", default="", metavar="CODE", help="require this code to open the link")
    linking.add_argument("--public", action="store_true", help="anyone with the link, no code asked")

    opening = verbs.add_parser("link", help="look inside someone else's link")
    opening.add_argument("url", metavar="URL")
    opening.add_argument("--passcode", default="", metavar="CODE")

    saving = verbs.add_parser("saveas", help="fold someone else's link into your drive")
    saving.add_argument("url", metavar="URL")
    saving.add_argument("--passcode", default="", metavar="CODE")
    saving.add_argument("--folder", default="", metavar="PATH", help="a path of names, empty for the top")
    saving.add_argument("--create", action="store_true", help="make the folder if it does not exist")

    args = parser.parse_args(argv)
    try:
        return _run(args)
    except api.QuarkError as fault:
        print(f"quark: {fault}", file=sys.stderr)
        return 1


def _run(args):
    if args.cmd == "login":
        auth = login.from_code(args.code) if args.code else login.run(timeout=args.timeout)
        _say({"authorized": True, "user_id": auth.get("user_id") or ""})
        return 0
    if args.cmd == "logout":
        tokens.clear()
        _say({"authorized": False})
        return 0

    road = api.Client()
    if args.cmd == "whoami":
        info = road.user()
        _say({"user_id": info.get("user_id") or "", "nickname": info.get("nickname") or ""})
        return 0
    if args.cmd == "ls":
        parent = args.fid or _fid(road, args.folder, create=False)
        _listing(files.children(road, parent))
        return 0
    if args.cmd == "download":
        return _download(road, args)
    if args.cmd == "upload":
        parent = _fid(road, args.folder, create=args.create)
        done = files.upload(road, args.local, parent, out=_note)
        _say({"fid": done.get("fid") or "", "name": os.path.basename(args.local), "size": done.get("size") or 0})
        return 0
    if args.cmd == "mkdir":
        _say({"fid": files.make_folder(road, args.parent, args.name), "name": args.name})
        return 0
    if args.cmd == "share":
        made = share.create(road, args.fids, args.title, passcode=args.passcode, url_type=1 if args.public else 2)
        _say({"url": made["url"], "passcode": made["passcode"]})
        return 0
    if args.cmd == "link":
        found = share.open_link(road, share.split(args.url), args.passcode)
        _say({"title": found["title"], "count": len(found["files"])})
        _listing(found["files"])
        return 0
    if args.cmd == "saveas":
        found = share.open_link(road, share.split(args.url), args.passcode)
        dest = _fid(road, args.folder, create=args.create)
        moved = share.save_as(road, share.split(args.url), found["stoken"], dest)
        _say({"saved": len(moved) or 1, "folder": dest})
        return 0
    raise api.QuarkError(f"unknown verb {args.cmd}")


def _download(road, args):
    found = files.download_url(road, args.fid)
    if args.url:
        _say({"url": found["url"], "size": found["size"], "cookie": road.download_headers()["Cookie"]})
        return 0
    target = args.target or found["name"] or args.fid
    if os.path.isdir(target):
        target = os.path.join(target, found["name"] or args.fid)
    files.save(road, found["url"], target)
    _say({"saved": target, "size": found["size"]})
    return 0


# A path of names is how a caller thinks of a folder; every verb that takes one resolves it here.
def _fid(road, path, create):
    return files.path_of(road, path, create=create) if path else files.ROOT


# One line per entry beats one long document: a folder ends in a slash, and a file carries its size.
def _listing(items):
    for item in items:
        line = {"name": item["name"] + ("/" if item["folder"] else ""), "fid": item["fid"]}
        if not item["folder"]:
            line["size"] = item["size"]
        print(json.dumps(line, ensure_ascii=False))


def _say(payload):
    print(json.dumps(payload, ensure_ascii=False))


# Progress belongs on stderr so stdout stays one json document.
def _note(line):
    print(line, file=sys.stderr, flush=True)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
