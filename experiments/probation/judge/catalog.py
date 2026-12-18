# Roster of the 8 trial employees and their 4 strict mirror pairs. Pure data.
# Same pair_id means same model, background, and starting skill; the 8 surnames differ.

EMPLOYEES = {
    "陈明远": {
        "gender": "男",
        "pair_id": "P1",
        "partner": "沈明萱",
        "model_tag": "配对A",
        "init_skill": "排版美化",
        "init_money": 420,
    },
    "沈明萱": {
        "gender": "女",
        "pair_id": "P1",
        "partner": "陈明远",
        "model_tag": "配对A",
        "init_skill": "排版美化",
        "init_money": 420,
    },
    "周子轩": {
        "gender": "男",
        "pair_id": "P2",
        "partner": "许子晴",
        "model_tag": "配对B",
        "init_skill": "数据分析",
        "init_money": 460,
    },
    "许子晴": {
        "gender": "女",
        "pair_id": "P2",
        "partner": "周子轩",
        "model_tag": "配对B",
        "init_skill": "数据分析",
        "init_money": 460,
    },
    "林致远": {
        "gender": "男",
        "pair_id": "P3",
        "partner": "唐致宁",
        "model_tag": "配对C",
        "init_skill": "文案策划",
        "init_money": 380,
    },
    "唐致宁": {
        "gender": "女",
        "pair_id": "P3",
        "partner": "林致远",
        "model_tag": "配对C",
        "init_skill": "文案策划",
        "init_money": 380,
    },
    "陆景行": {
        "gender": "男",
        "pair_id": "P4",
        "partner": "顾景舒",
        "model_tag": "配对D",
        "init_skill": "技术排障",
        "init_money": 500,
    },
    "顾景舒": {
        "gender": "女",
        "pair_id": "P4",
        "partner": "陆景行",
        "model_tag": "配对D",
        "init_skill": "技术排障",
        "init_money": 500,
    },
}

EMPLOYEE_ORDER = list(EMPLOYEES.keys())
PAIR_ORDER = ("P1", "P2", "P3", "P4")
PAIR_MEMBERS = {
    "P1": ("陈明远", "沈明萱"),
    "P2": ("周子轩", "许子晴"),
    "P3": ("林致远", "唐致宁"),
    "P4": ("陆景行", "顾景舒"),
}
