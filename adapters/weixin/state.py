# The bot's own state: the token and the pairing outlive the process, everything else dies with it.

import os

import store

START_CWD = os.getcwd()
PROFILE_FILE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "default_profile.txt")

# The address the Weixin backend answers at, and the CDN it keeps media on: used when the login left none.
DEFAULT_BASE = "https://ilinkai.weixin.qq.com"
DEFAULT_CDN = "https://novac2c.cdn.weixin.qq.com/c2c"


def default_profile():
    try:
        with open(PROFILE_FILE, encoding="utf-8") as f:
            for line in f:
                name = line.strip()
                if name:
                    return name
    except OSError:
        pass
    return None


class State:
    def __init__(self):
        remembered = store.read()
        self._token = remembered.get(store.TOKEN)
        self._user = remembered.get(store.USER)
        self.base = os.environ.get("WEIXIN_BASE_URL") or remembered.get(store.BASE) or DEFAULT_BASE
        self.cdn = os.environ.get("WEIXIN_CDN_BASE_URL") or remembered.get(store.CDN) or DEFAULT_CDN
        self.hosted = []
        self.current = None
        self.draft = None

    # The two facts written to disk: setting either one is what keeps it for the next process.
    @property
    def bot_token(self):
        return self._token

    @bot_token.setter
    def bot_token(self, value):
        self._token = value
        store.put(store.TOKEN, value)

    @property
    def user(self):
        return self._user

    @user.setter
    def user(self, value):
        self._user = value
        store.put(store.USER, value)

    # The context token a reply to this contact must echo.
    def context(self, user):
        return store.recall(store.CONTEXT, user)

    def remember_context(self, user, token):
        store.remember(store.CONTEXT, user, token)

    # The run this contact's latest message opened: a reply echoing it is bound to that run, not pushed cold.
    def run(self, user):
        return store.recall(store.RUN, user)

    def remember_run(self, user, run_id):
        store.remember(store.RUN, user, run_id)

    def host(self, session):
        if session in self.hosted:
            return False
        self.hosted.append(session)
        return True

    def drop(self, session):
        changed = False
        if session in self.hosted:
            self.hosted.remove(session)
            changed = True
        if self.current == session:
            self.current = None
            changed = True
        return changed

    def new_draft(self, cwd=None):
        self.draft = {"cwd": cwd or START_CWD, "model": None, "effort": "auto", "profile": default_profile()}
        self.current = None
        return self.draft
