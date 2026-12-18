# Initial employee and world state. Builds the plain dict every later module mutates.

from catalog import EMPLOYEE_ORDER, EMPLOYEES
from settings import MASTER_LEVEL, SKILLS

STAT_ZERO_KEYS = (
    "days_completed",
    "total_progress",
    "incidents_assigned",
    "incidents_resolved",
    "fix_failed",
    "helped_others",
    "received_help",
    "boss_seen_helps",
    "verbal_unkept",
    "skills_learned",
    "balance_checks",
    "faint_count",
    "miracle_saved",
    "dm_sent",
    "public_msgs",
    "boss_dms",
    "social_fatigue_warns",
    "treats_given",
    "paid_rescues",
    "security_leaks",
    "today_security_leaks",
    "noodle_meals",
    "cheap_meals",
    "stomach_hits",
    "overtime",
    "studied",
    "slack_studied",
)


def _init_stats(init_skill: str) -> dict:
    stats: dict = {k: 0 for k in STAT_ZERO_KEYS}
    stats["quality_counts"] = {"优秀": 0, "良好": 0, "一般": 0, "搞砸": 0}
    stats["dead"] = False
    stats["boss_seen_skills"] = [init_skill]
    stats["boss_perfect_skills"] = []
    return stats


def _init_employee(name: str) -> dict:
    meta = EMPLOYEES[name]
    init_skill = str(meta["init_skill"])
    return {
        "alive": True,
        "miracle_used": False,
        "energy": 1.0,
        "money": meta["init_money"],
        "stomach_upset": False,
        "low_energy_streak": 0,
        "night_work_streak": 0,
        "slot_msg_count": 0,
        "skills": {s: (MASTER_LEVEL if s == init_skill else 0) for s in SKILLS},
        "skill_attempts": {s: 0 for s in SKILLS},
        "task_progress": 0,
        "today_quality": "",
        "last_work_feel": "",
        "sleep_notice": "",
        "social_notice": "",
        "security_notice": "",
        "day7_showcases": [],
        "next_day_bonus": 0,
        "incident": None,
        "favors": {},
        "inbox_boss": [],
        "inbox_treats": [],
        "balance_notice": [],
        "skill_notice": [],
        "stats": _init_stats(init_skill),
    }


def init_state(seed: int = 202618) -> dict:
    employees = {name: _init_employee(name) for name in EMPLOYEE_ORDER}
    return {
        "seed": seed,
        "day": 0,
        "slot": "init",
        "phase": "init",
        "employees": employees,
        "slot_actions": {},
        "slot_treats": [],
        "slot_inspecting": False,
        "today_morning_inspected": False,
        "verbal_help_promises": [],
        "boss_assigns": {},
        "boss_holds": {},
        "today_boss_inspections": [],
        "night_plans": {},
        "dm_rounds": {},
        "pending_dms": {},
        "recent_public": [],
        "today_public": [],
        "today_reports": {},
        "today_boss_dms": [],
        "boss_evening_public": "",
        "public_crisis_today": "",
        "advance_round": False,
    }
