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
├── MANIFEST.json              # 实验元数据（见第 3 节）
├── <name>.orchestrator.yml    # 编排文件（固定随机种子、并发数、模型 ID）
├── models.example.yml         # 模型配置模板（密钥一律用 ${ENV_VAR} 占位符）
├── config.yaml                # 如有额外运行时配置
├── judge/                     # 裁判脚本与提示词快照（注明 Python 版本及依赖）
├── analysis/                  # 生成论文图表与统计结果的脚本
├── data/                      # 原始推演产物（checkpoint.json、events.jsonl、probes.jsonl 等）
└── dependency/
    ├── mypi-src-<hash>.tar.gz # 对应 commit 的 MyPi 源码归档（含 Cargo.lock）
    ├── mypi-<platform>.tar.gz # 可选：对应 Release 的预编译单文件二进制
    ├── SHA256SUMS.txt         # 归档与二进制校验和
    └── cargo-vendor.tar.gz    # 可选：完全离线构建用依赖包（体积较大，建议放 Zenodo/OSF）
```

## 3. 建议在 MANIFEST.json 中记录的字段

托管 LLM 服务可能会静默更新，建议至少记录以下信息，便于区分“复现代码逻辑”与“重跑模型输出”：

- `mypi_version`：例如 `0.1.0+a1b2c3d`
- `mypi_commit`：完整 Git commit hash
- `python_version`：裁判与分析脚本使用的 Python 版本（若仅用标准库，显式注明 `stdlib-only`）
- `models`：实际调用的模型 ID、供应商名称、推理强度等参数
- `seeds`：实验使用的全部随机种子列表
- `run_window`：实验起止日期（UTC 或带时区时间戳）
- `notes`：任何影响结果的已知环境变量或额外说明

## 4. 打包前检查清单

- 不要打包真实的 `models.yml` 或任何 API Key；只保留使用 `${ENV_VAR}` 占位符的 `models.example.yml`。
- 检查 `data/` 下的日志与 `README.md`，避免泄露本机私钥、私有网关地址或无关本地路径。
- 源码归档中保留 `Cargo.lock` 即可在联网环境下精确还原 Rust 依赖；仅当审稿或归档要求完全断网构建时，再补充 `cargo vendor`。
- 对 `dependency/` 下的归档与二进制生成 `SHA256SUMS.txt` 校验和。
