# In-memory session state for the current bot process; nothing is written to disk.

import os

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
        self.bot_token = None
        self.user = None
        self.hosted = []
        self.current = None
        self.draft = None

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
