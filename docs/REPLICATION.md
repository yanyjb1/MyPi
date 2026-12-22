# 学术引用与复现包打包建议

[English](REPLICATION.en.md)

MyPi 采用滚动发行（版本号形如 `0.1.0+<short-commit>`）。如果你在论文或研究项目中使用了本项目的编排引擎（`mypi conduct`）进行多智能体推演，建议按以下方式固定版本并打包复现材料。

## 1. 引用与版本固定

- 引用元数据见根目录 [CITATION.cff](../CITATION.cff)（GitHub 仓库右侧栏会自动提供 BibTeX / APA 引用格式）。
- 因为主分支持续更新，引用时务必写明实验实际使用的完整或 7 位 Git commit hash（例如 `MyPi v0.1.0+a1b2c3d`）。
- 建议在复现材料中记录对应源码的归档或固定 tag；如需预编译二进制，可直接使用仓库自带的 [.github/workflows/release.yml](../.github/workflows/release.yml)：在自己的 fork 中推送一个 `v*` tag（例如 `v0.1.0-exp-202612`），GitHub Actions 会自动编译全平台二进制并生成 `SHA256SUMS.txt` 发布为 GitHub Release。

## 2. 推荐复现包目录结构

```text
<experiment-name>/
├── README.md                  # 复现说明：环境要求、运行命令、目录说明
├── MANIFEST.json              # 实验元数据等
├── <name>.orchestrator.yml    # 编排文件（固定随机种子、并发数、模型 ID）
├── models.example.yml         # 模型配置模板，包含温度、采样等（密钥使用占位符替代）
├── config.yaml                # 如有额外运行时配置
├── judge/                     # 裁判脚本与提示词快照（注明 Python 版本及依赖）
├── analysis/                  # 生成论文图表与统计结果的脚本
├── data/                      # 原始推演产物（checkpoint.json、events.jsonl、probes.jsonl 等）
└── dependency/
    ├── mypi-src-<hash>.tar.gz # 对应 commit 的 MyPi 源码归档（含 Cargo.lock）
    ├── mypi-<platform>.tar.gz # 可选：对应 Release 的预编译单文件二进制，但更推荐利用GitHub actions自行编译并发tag。
    ├── SHA256SUMS.txt         # 归档与二进制校验和
    └── cargo-vendor.tar.gz    # 可选：完全离线构建用依赖包（体积较大，建议放 Zenodo/OSF）
```
