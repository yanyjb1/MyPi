# The bot's own state: the token and the paired account outlive the process, everything else dies with it.

import os

import store

START_CWD = os.getcwd()
PROFILE_FILE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "default_profile.txt")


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