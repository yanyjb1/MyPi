# mypi's Weixin front end: it talks to the Weixin iLink API for updates and to the bridge's door for everything else.
#
# The session being talked to keeps one stream open, and what it writes is said as each block lands. A session
# handed over is the bridge's to keep booked; it has no stream of ours, and one poll says when its round ended.

import os
import queue
import shlex
import sys
import threading
import time

import attach
import commands
import login
import read
import words
from bot import STALE_PAUSE, BotError, Gone, Outbox, StaleToken, Weixin
from bridge import CLOSED, IDLE, Door, Refused, said
from show import address, now, shorten, size, split_address, stamp
from state import START_CWD, State
from turn import Turn, counts

# How many sessions the bot may hand to the bridge; a fourth is refused, never bought at another's cost.
MOST = 3

# How long the door may take to answer one question.
PATIENCE = 60

# How often the bot says it is typing in the session being talked to.
# How long a block of prose may sit unsent before it leaves anyway: the bridge drops `boundary` when an
# adapter switches thinking off, and a round would then say nothing until its very end.
FLUSH = 1.2

TYPING = 4.0

# How long the bot waits before asking for a dropped stream again.
RECONNECT = 2

# How long the loop waits before reading the queue again after a failure it did not expect.
RETRY = 5

# The most the bot waits between two tries at a stream the proxy keeps dropping.
RECONNECT_CAP = 30

# How often a session handed to the bridge is asked whether its round is still running.
POLL = 3.0

HOST = os.environ.get("WEIXIN_BRIDGE_HOST", "127.0.0.1")
PORT = int(os.environ.get("WEIXIN_BRIDGE_PORT", "8737"))

# The name this adapter answers to in adapters.yml; the door refuses any other.
ADAPTER = "weixin"

# How much of a round's words a phone shows when one line has to carry them.
PREVIEW = 50

# How long the bot waits for Weixin to answer the boot check before giving up.
HELLO = 2
HELLO_CAP = 30

# The item shapes a phone sends: a picture, a voice note, a file. This bot reads the first and the last.
IMAGE = 2
VOICE = 3
FILE = 4

# What one outgoing file may weigh: the ceiling the send path refuses above.
SEND = 50 * 1024 * 1024


# This interpreter and this script, quoted so a space in either path survives: the head of the line a model runs to send a file back.
def run_line():
    if os.name == "nt":
        return " ".join(f'"{one}"' for one in (sys.executable, os.path.abspath(__file__)))
    return shlex.join((sys.executable, os.path.abspath(__file__)))


SCRIPT = run_line()


# The words of one message: its first text item, else a voice message's own transcript, else nothing.
def body_of(items):
    for item in items or []:
        if item.get("type") == 1:
            text = (item.get("text_item") or {}).get("text")
            if text is not None:
                return str(text)
        if item.get("type") == VOICE:
            text = (item.get("voice_item") or {}).get("text")
            if text:
                return text
    return ""


class Live:
    # The session being talked to: its stream, the round in it, and its own reader.

    def __init__(self, app, session):
        self.app = app
        self.session = session
        self.feed = app.door.watch(session)
        self.turn = Turn()
        self.dropped = False
        self.typing = 0.0
        self.rturn = None
        self.seen = 0
        self.skip = 0
        # When the block being written last grew, so prose leaves even if no `boundary` ever arrives.
        self.pending = 0.0
        self.thread = threading.Thread(target=self.run, name=f"live-{session}", daemon=True)
        self.thread.start()

    # A stream that ends is asked for again: a bridge restart only means the connection went.
    def run(self):
        patience = RECONNECT
        while True:
            frame = self.feed.take(0.5)
            if self.dropped:
                return
            if frame is CLOSED:
                self.app.log(words.t("stream_lost", session=self.session))
                # The prose no block ended yet still leaves: the door replays only what it sent, not what never left here.
                self.close_block()
                # A round whose stream ended may have ended with it: the bot claims to be running only once the door says so again.
                self.turn.lapse()
                if not self.app.exists(self.session):
                    self.app.forget(self.session)
                    self.app.say(words.t("session_gone", session=self.session))
                    return
                time.sleep(patience)
                patience = min(patience * 2, RECONNECT_CAP)
                # The door replays a running round to whoever asks again: say only what this bot has not said.
                self.skip = self.seen
                if self.dropped:
                    return
                self.feed = self.app.door.watch(self.session)
                continue
            patience = RECONNECT
            if frame is IDLE:
                self.quiet()
                continue
            self.absorb(frame)

    # No frame arrived: a round still running says what it is doing, at a beat and no faster.
    def quiet(self):
        now = time.time()
        if self.turn.due(now):
            self.app.say(counts(self.turn.drain(now)))
            self.app.bot.typing(self.app.chat, self.app.state.context(self.app.chat))
        # No `boundary` may ever come: an adapter that switched thinking off is fed no such frame, so a block
        # that has stopped growing leaves on its own beat instead of waiting for the round to end.
        if self.turn.block and now - self.pending >= FLUSH:
            self.close_block()

    def absorb(self, frame):
        name = frame.get("name")
        payload = frame.get("payload") or {}
        if name == "signal":
            return
        # The door buffers a running round frame by frame and replays it whole to a reconnect: what was said is counted, and swallowed on its way back.
        turn = payload.get("turn")
        if turn is not None and turn != self.rturn:
            self.rturn = turn
            self.seen = 0
            self.skip = 0
        if payload.get("ranges") is not None:
            # The door replays the round from its first frame until the turn ends, so a batch receipt is swallowed like the pieces around it; only the receipt that ends the turn resets the count and closes the round.
            if payload.get("closed", True):
                self.seen = 0
                self.skip = 0
                self.close_round(turn)
            return
        if self.skip:
            self.skip -= 1
            return
        self.seen += 1
        if name == "notice":
            text = payload.get("text")
            self.app.say(said(text) if isinstance(text, dict) else str(text))
            return
        kind = payload.get("kind")
        if not self.turn.running:
            # A round opens with its first piece; a turn the loop opened itself is named by that piece's own frame.
            self.turn.begin(turn, name, time.time())
        if kind == "text":
            self.turn.say(str(payload.get("text") or "").replace("\r\n", "\n").replace("\r", "\n"))
            self.pending = time.time()
        elif kind == "boundary":
            self.close_block()
        elif kind == "tool_start":
            # A call opening ends the prose before it: an adapter fed no `boundary` has no other end.
            self.close_block()
            self.turn.start(payload.get("call_id"), payload.get("name"))
        elif kind == "tool_end":
            self.turn.end(payload.get("call_id"), payload.get("ok"))

    # One block ended: its words leave as one message, so a long round is several of them.
    def close_block(self):
        text = self.turn.flush()
        if text:
            self.app.say(text)

    # The round is over: the tail no block ended still leaves whole.
    def close_round(self, round_id):
        closed = self.turn.close(round_id)
        if closed is None:
            return
        unsaid, _ = closed
        if unsaid:
            self.app.say(unsaid)
        # The round is over, so the phone stops showing a typing that will never become words.
        self.app.bot.typing(self.app.chat, self.app.state.context(self.app.chat), status=2)

    def stop(self):
        self.dropped = True
        self.feed.close()


class App:
    def __init__(self, state):
        self.state = state
        self.door = Door(HOST, PORT, ADAPTER, PATIENCE)
        self.lives = {}
        self.turns = {}
        self.chat = state.user
        self.picks = []
        self.picks_kind = None
        # Messages the poll loop has taken off the wire this thread has not answered yet.
        self.inbox = queue.Queue()
        # The hand-overs whose one notice has already gone out.
        self.seen_end = set()
        token = self.find_token()
        self.bot = Weixin(token, state.base, state.cdn)
        self.state.bot_token = token
        self.outbox = Outbox(self.bot)

    # The token: remembered, from the environment, or a `token.txt` beside this script.
    def find_token(self):
        token = self.state.bot_token or os.environ.get("WEIXIN_BOT_TOKEN")
        if token:
            return token.strip()
        beside = os.path.join(os.path.dirname(os.path.abspath(__file__)), "token.txt")
        if os.path.isfile(beside):
            with open(beside, encoding="utf-8") as f:
                token = f.read().strip()
            if token:
                return token
        # No token anywhere: scan for one now, which writes it where the next boot finds it.
        return login.run_login(self.state)

    # The language the whole bot speaks, read from the server once at startup.
    def speak(self):
        try:
            answer = self.door.call("config", {"key": "config.ui.lang"})
        except Refused as e:
            self.log(f"cannot read config.ui.lang: {e.message}")
            return
        words.choose(answer.get("value"))

    def log(self, line):
        print(f"{time.strftime('%H:%M:%S')} {line}", flush=True)

    # A line the phone is owed: it waits in the outbox, so a wire that drops loses nothing.
    def say(self, text):
        self.outbox.put(self.chat, text, self.state.context(self.chat), self.state.run(self.chat))

    # Say what this process is, then become a fresh one: `execv` keeps the pid, so the door's child is still the door's child.
    def restart(self):
        try:
            self.bot.send(self.chat, words.t("restarting"), self.state.context(self.chat), self.state.run(self.chat))
        except BotError as e:
            self.log(f"cannot say it is restarting: {e}")
        sys.stdout.flush()
        os.execv(sys.executable, [sys.executable, os.path.abspath(__file__)])

    def current(self):
        return self.state.current

    # Say what a session writes as it writes it: one stream, which is what keeps it alive on the server.
    def listen(self, session):
        if session not in self.lives:
            self.lives[session] = Live(self, session)

    # Hand a session to the bridge: its stream ends here, and the door keeps it booked instead.
    def host(self, session):
        if session in self.state.hosted:
            return True, None
        if len(self.state.hosted) >= MOST:
            return False, "full"
        try:
            self.door.ask("host", "attach", {"session": session})
        except Refused as e:
            self.log(f"cannot host {session}: {e.message}")
            return False, e
        live = self.lives.pop(session, None)
        if live:
            # The round it was in when handed over is the truth the first poll compares against.
            self.turns[session] = live.turn.running
            live.stop()
        # This hand-over owes one notice, and only this one: a later hand-over of the same session owes its own.
        self.seen_end.discard(session)
        if self.state.current == session:
            self.state.current = None
        self.state.host(session)
        return True, None

    # Park the current session in the background before switching away; returns False only if hosting is full.
    def park_current(self):
        before = self.state.current
        if before is None:
            return True
        ok, err = self.host(before)
        if ok:
            self.say(words.t("auto_hosted", session=before))
            return True
        if err == "full":
            self.say(words.t("attach_full", session=before))
            return False
        self.forget(before)
        if isinstance(err, Refused) and err.code == "no_session":
            self.say(words.t("session_gone", session=before))
        else:
            reason = err.message if isinstance(err, Refused) else str(err)
            self.say(words.t("auto_host_failed", session=before, reason=reason))
        return True

    # Check whether a session still exists on the server; network errors assume it still does.
    def exists(self, session):
        try:
            self.door.call("meta", {"session": session})
            return True
        except Refused as e:
            return e.code != "no_session"

    # Drop all local state and stream for a session without calling host/release.
    def forget(self, session):
        live = self.lives.pop(session, None)
        if live:
            live.stop()
        self.state.drop(session)
        self.turns.pop(session, None)
        self.seen_end.discard(session)

    # Take a session back from the door: whoever watches it now is what keeps it alive.
    def unhost(self, session):
        if session not in self.state.hosted:
            return
        try:
            self.door.ask("host", "release", {"session": session})
        except Refused:
            pass
        self.state.drop(session)
        self.turns.pop(session, None)

    # Forget it entirely: no stream of ours, nothing kept by the door.
    def release(self, session):
        live = self.lives.pop(session, None)
        if live:
            live.stop()
        try:
            self.door.ask("host", "release", {"session": session})
        except Refused:
            pass
        self.state.drop(session)
        self.turns.pop(session, None)

    # Whether that session is mid-round, as the door last said.
    def running(self, session):
        live = self.lives.get(session)
        if live is not None:
            return live.turn.running
        return self.turns.get(session, False)

    # Ask at once and then at a beat, so a session just handed over is reported the moment its round ends.
    def watch_hosted(self):
        while True:
            try:
                self.check()
            except Exception as e:  # noqa: BLE001 - a kept session outlives any one question about it
                self.log(f"check failed: {e!r}")
            time.sleep(POLL)

    # What the door says of every kept session now: one whose round ended is said once, with the words it wrote.
    def check(self):
        if not self.state.hosted:
            self.turns.clear()
            return
        try:
            listing = self.door.ask("host", "list")
        except Refused:
            return
        running = {item.get("session"): bool(item.get("turn")) for item in listing.get("sessions") or []}
        for session in list(self.state.hosted):
            if session not in running and not self.exists(session):
                self.forget(session)
                self.say(words.t("session_gone", session=session))
                continue
            now_ = running.get(session, False)
            was = self.turns.get(session, False)
            self.turns[session] = now_
            # One notice per handing over: after it, this session runs and ends as it likes, and the phone stays quiet.
            if was and not now_ and self.noticed(session) and self.current() != session:
                text = read.newest_words(self.door, session)
                line = words.t("round_ended", session=session, words=shorten(text, PREVIEW) or words.t("no_words"))
                self.say(f"[{session}] {line}")

    # The first round to end under the door is the one a hand-over reports; every later one is the phone's silence.
    def noticed(self, session):
        if session in self.seen_end:
            return False
        self.seen_end.add(session)
        return True

    # Where a setting lands: the session being talked to, else the draft.
    def target(self):
        if self.state.current is not None:
            return {"session": self.state.current, "draft": False}
        if self.state.draft:
            return {"session": None, "draft": True}
        return None

    # The rungs the target's model declares, from that model's own entry.
    def rungs(self, target):
        model = self.state.draft.get("model") if target["draft"] else None
        if not model and not target["draft"]:
            try:
                model = address(self.door.call("meta", {"session": target["session"]}))
            except Refused:
                return []
        if not model:
            try:
                model = self.door.call("config", {"key": "config.server.api.defaultModel"}).get("value")
            except Refused:
                return []
        if not model:
            return []
        try:
            entry = self.door.call("config", {"key": f"models.model.{model}"})
        except Refused:
            return []
        return [rung for rung in (entry.get("value") or {}).get("reasoningEfforts") or []]

    def where(self, target):
        if target["draft"]:
            return self.state.draft.get("cwd") or ""
        try:
            return self.door.call("meta", {"session": target["session"]}).get("cwd") or ""
        except Refused:
            return ""

    def window_of(self, model):
        if not model:
            return 0
        try:
            entry = self.door.call("config", {"key": f"models.model.{model}"})
        except Refused:
            return 0
        return int((entry.get("value") or {}).get("contextWindow") or 0)

    def handle(self, message):
        items = message.get("item_list") or []
        try:
            item = attach.receive(self.bot, items)
        except BotError as e:
            self.say(words.t("attach_failed", words=e))
            return
        text = body_of(items).strip()
        # An attachment is a message to the model whatever its caption says, and the line naming its path rides with it.
        if item is not None:
            note = attach.note(item, SCRIPT)
            self.talk(f"{text}\n\n{note}" if text else note, stamp(message.get("create_time_ms")))
            return
        kind = attach.untaken(items)
        if kind:
            self.say(words.t("attach_untaken", kind=kind))
            return
        if not text:
            self.say(words.t("text_only"))
            return
        if text.startswith("/"):
            head, _, rest = text.partition(" ")
            commands.run(self, head[1:].strip().lower(), rest.strip())
            return
        self.talk(text, stamp(message.get("create_time_ms")))

    def talk(self, text, sent=None):
        if self.state.current is not None:
            self.send_to(self.state.current, text, sent)
            return
        if self.state.draft:
            self.spawn(text, sent)
            return
        self.say(words.t("no_current"))

    def send_to(self, session, text, sent=None):
        self.listen(session)
        ask = {"session": session, "text": text}
        ask.update(self.decorate(session, sent))
        try:
            self.door.subscribe("submit", ask)
        except Refused as e:
            if e.code == "busy":
                self.door.post("mailbox", {"session": session, "text": text, **ask})
                self.say(words.t("queued", session=session))
                return
            self.say(f"…{e.message}")

    # The two moments a turn is bounded by, as the prefix and suffix the server takes: a chat has no clock the model can otherwise see.
    # Only include the last-reply prefix when the very last block in the session was an assistant prose block.
    def decorate(self, session, sent):
        result = {"suffix": words.t("message_suffix", at=sent or now())}
        block = read.last_block(self.door, session)
        if block and block.get("kind") == "assistant" and (block.get("content") or "").strip() and block.get("ts"):
            result["prefix"] = words.t("reply_prefix", at=block["ts"])
        return result

    def spawn(self, text, sent=None):
        draft = self.state.draft
        ask = {"cwd": draft.get("cwd") or START_CWD, "fallback": False}
        if draft.get("model"):
            pair = split_address(draft["model"])
            if pair:
                ask["model"] = {"provider": pair[0], "model": pair[1]}
        if draft.get("effort"):
            ask["effort"] = draft["effort"]
        if draft.get("profile"):
            ask["profile"] = draft["profile"]
        try:
            answer = self.door.post("init", ask)
        except Refused as e:
            if ask.get("profile") and "unknown profile" in (e.message or "").lower():
                bad = ask.pop("profile")
                self.say(words.t("profile_fallback", profile=bad))
                try:
                    answer = self.door.post("init", ask)
                except Refused as e2:
                    self.say(words.t("spawn_failed", words=e2.message))
                    return
            else:
                self.say(words.t("spawn_failed", words=e.message))
                return
        session = answer.get("session")
        if not session:
            self.say(words.t("spawn_no_id"))
            return
        self.state.draft = None
        self.state.current = session
        self.listen(session)
        note = words.t("spawned", session=session)
        if answer.get("cwd"):
            note += words.t("spawn_cwd", cwd=answer["cwd"])
        self.say(note)
        self.send_to(session, text, sent)

    # Say the bot is up: notifyStart is what the backend needs before it pushes a new message, and a token it refuses ends the process.
    def hello(self):
        patience = HELLO
        while True:
            try:
                self.bot.me()
            except (Gone, StaleToken) as e:
                raise SystemExit(f"the bot token is refused: {e}")
            except BotError as e:
                self.log(f"cannot reach the weixin backend, trying in {patience}s: {e}")
                time.sleep(patience)
                patience = min(patience * 2, HELLO_CAP)
                continue
            return

    def run(self):
        self.hello()
        self.speak()
        # After the language is known, so the boot line arrives in it.
        self.say(words.t("awake"))
        threading.Thread(target=self.watch_hosted, name="watch-hosted", daemon=True).start()
        threading.Thread(target=self.drain_inbox, name="inbox", daemon=True).start()
        while True:
            try:
                self.cycle()
            except StaleToken:
                self.log(f"the token went stale; pausing {STALE_PAUSE // 60} min")
                time.sleep(STALE_PAUSE)
            except Exception as e:  # noqa: BLE001 - a long conversation outlives any one failure of the loop
                self.log(f"loop failed: {e!r}")
                time.sleep(RETRY)

    # One long-poll of the phone's queue: the poll loop only hands each message on, so nothing it does can delay the next poll.
    def cycle(self):
        for message in self.bot.poll():
            self.inbox.put(message)

    # Messages are answered in the order they arrived, on a thread of their own: an attachment is downloaded before it can be read, and that wait belongs to nobody else.
    def drain_inbox(self):
        while True:
            self.admit(self.inbox.get())

    def admit(self, message):
        # Our own sent messages come back in the same queue; only a person's words are answered.
        if message.get("message_type") == 2:
            return
        sender = message.get("from_user_id")
        if not sender:
            return
        token = message.get("context_token")
        if token:
            self.state.remember_context(sender, token)
        # The run this message opened: every reply in the round echoes it, which is what the backend binds them to.
        self.state.remember_run(sender, message.get("run_id"))
        if self.state.user is None:
            self.state.user = sender
            self.chat = self.state.user
            self.log(f"paired with {self.chat}")
            self.say(words.t("paired"))
        # One account, one contact: a stranger's message is not answered.
        if sender != self.state.user:
            return
        self.chat = self.state.user
        try:
            self.handle(message)
        except Exception as e:  # noqa: BLE001 - one bad command must not stop the bot
            self.log(f"handle failed: {e!r}")
            self.say(words.t("handle_failed", words=e))


def main(argv):
    # A line the console cannot encode is a line lost: a front end started without a terminal runs on a code page, and `zh` does not fit in one. The log survives, the thread stays up.
    hook = getattr(sys.stdout, "reconfigure", None)
    if hook:
        hook(errors="replace")
    state = State()

    # A login asked for on its own line runs the scan, writes the facts, and leaves.
    if "--login" in (argv or []):
        login.run_login(state)
        return 0
    state = State()

    if argv and any(flag in argv for flag in ("--say", "--file")):
        return once(state, argv)

    App(state).run()
    return 0


# A one-shot line or file to the paired account: what a model holding a path can run, and the only way to test from this side.
def once(state, argv):
    app = App(state)
    app.speak()
    target, mode, rest = parse_once(argv)
    target = target or state.user or os.environ.get("WEIXIN_USER_ID")
    if not target:
        raise SystemExit(words.t("no_pairing"))
    app.chat = target
    if mode == "--say":
        if not rest:
            raise SystemExit(words.t("say_need_words"))
        app.bot.send(target, " ".join(rest), state.context(target), state.run(target))
        return 0
    path, caption = options(rest)
    if not path or not os.path.isfile(path):
        raise SystemExit(words.t("file_missing", path=path or ""))
    name = os.path.basename(path)
    if os.path.getsize(path) > SEND:
        raise SystemExit(words.t("file_too_big", size=size(SEND)))
    try:
        if is_photo(name):
            app.bot.send_image(target, path, caption, state.context(target), state.run(target))
        else:
            app.bot.send_file(target, path, caption, state.context(target), state.run(target))
    except BotError as e:
        raise SystemExit(words.t("file_failed", words=e)) from e
    app.bot.send(target, words.t("file_sent", name=name), state.context(target), state.run(target))
    print(words.t("file_sent", name=name))
    return 0


def parse_once(argv):
    rest = list(argv)
    target = None
    mode = None
    tail = []
    while rest:
        one = rest.pop(0)
        if one == "--user" and rest:
            target = rest.pop(0)
        elif mode is None and one in ("--say", "--file"):
            mode = one
        else:
            tail.append(one)
    return target, mode, tail


# `--text` says what the file is; the path is the one argument that must be there.
def options(argv):
    rest = list(argv)
    path = None
    caption = None
    while rest:
        one = rest.pop(0)
        if one == "--text" and rest:
            caption = rest.pop(0)
        elif path is None:
            path = one
        elif caption is None:
            caption = one
        else:
            caption += " " + one
    return path, caption


# Whether this file goes as a picture: the formats Weixin shows in place, everything else as a document.
def is_photo(name):
    return os.path.splitext(name)[1].lower() in (".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp")


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
