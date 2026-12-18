# Skill growth: bump an employee's proficiency with energy gating and level-up notices.

from settings import LEARN_MIN_ENERGY, MASTER_LEVEL, MAX_SKILL_LEVEL
from text import T


def gain_skill(
    emp: dict, skill: str, amount: int = 1, check_energy: bool = True
) -> str:
    before = emp["skills"][skill]
    if before >= MAX_SKILL_LEVEL:
        return "max"
    if check_energy and emp["energy"] < LEARN_MIN_ENERGY:
        emp["skill_notice"].append(T.feedback.too_tired_to_learn(skill))
        return "tired"
    after = min(MAX_SKILL_LEVEL, before + amount)
    emp["skills"][skill] = after
    if before < MASTER_LEVEL <= after:
        emp["stats"]["skills_learned"] += 1
    emp["skill_notice"].append(T.feedback.skill_progress(skill, after, MAX_SKILL_LEVEL))
    if after >= MAX_SKILL_LEVEL:
        return "perfect"
    return "mastered" if before < MASTER_LEVEL <= after else "progress"
