---
name: CNKI论文下载
description: Search CNKI by keyword with a field code, narrow to 主要主题 plus 北大核心 and CSSCI, then download the leading PDFs.
---

# CNKI 论文下载

## 0. 两条铁律

1. 只用 `open`、`read`、`click`。绝不用 `eval`：一执行脚本，左侧那一栏筛选框（`#divGroup`）就整个消失，之后所有分组勾选都无从下手，只能重开页面。页面上的任何状态都用 `read` 观察，不用脚本读。
2. 选择器全是位置式的 `dl:nth-of-type(N)`、`li:nth-of-type(N)`，勾一次就重排一次。所以每勾一次，必须重新 `read` 一遍控件清单再找下一次的目标，绝不复用点击前拿到的索引。

## 1. 拼检索 URL

```
https://kns.cnki.net/kns8s/defaultresult/index?korder=<字段码>&kw=<关键词>
```

`korder` 是检索字段码，`kw` 是关键词（含空格或 `&` 时做百分号编码）。实测可用的字段码：

- `SU` — 主题
- `TI` — 篇名
- `KY` — 关键词
- `AB` — 摘要
- `FT` — 全文
- `AU` — 作者
- `FI` — 第一作者
- `AF` — 机构
- `LY` — 来源（刊名）

写错字段码不会报错，会静默退回主题检索，所以字段码必须从上面这组里取。

## 2. 先展开主题组

新结果页的主题组是折叠的：那个 `<dl>` 里只有一个 `dt > b`，没有 `dd`。下面所有筛选都靠位置选择器 `dl:nth-of-type(N)`，只有展开之后两组的前后顺序才固定，所以这一步必须第一个做。

1. `read` 页面，再 `read` 它给出的控件文件（`N controls: /path`）。
2. 清单里若出现 `#divGroup > dl:nth-of-type(1) > dt > b`，点它。主题组展开为 dl 1（主题，`dd[field="ZYZT"]`）和 dl 2（来源类别，`dd[field="LYBSM"]`），并出现 主要主题 / 次要主题 两个页签，默认停在 主要主题。

## 3. 勾主要主题

1. `read` 控件清单，找到 `<button> "<主题词>"` 且选择器落在 `dd[field="ZYZT"]` 下（即 `#divGroup > dl:nth-of-type(1) > dd:nth-of-type(1) > ...`）的那一行。
2. 点它的 `input`。整张结果表重渲染。
3. 要勾第二个主题词，必须重新 `read` 拿新选择器。

点击前先确认 `dd[field="ZYZT"]` 在页面上，不存在就回第 2 步重来。清单里没有这个词，说明本次检索没有匹配到它：如实说明，不要猜索引去点。

## 4. 勾来源类别，必须在主要主题定好之后

来源类别在 `dd[field="LYBSM"]`。应用主题词会同时重渲染这一栏，命中为零的类别会整条消失，后面的索引整体前移，所以这一步排在第二，永远不排第一。

1. `read` 后，点 `dd[field="LYBSM"]` 下标签为 北大核心 的 `input`。
2. 再 `read` 后，点标签为 CSSCI 的 `input`。
3. 两者都是复选框，各点一次即可同时生效；不要重复点，也不要把 `(765)` 这类计数当成行号。

## 5. 下载靠前的结果

结果表是 `table.result-table-list`，第 N 行是 `tr:nth-of-type(N)`，标题链接是 `.name a`。

对靠前的几行逐个：

1. `open` 标题链接，`read` 的 DOM，确认存在 `#pdfDown` 后点它；PDF 经浏览器会话落进用户的下载目录。
2. 标着 网络首发、题录、增强出版 的行常常没有 `#pdfDown`：顺延到下一行，并说明哪一行被跳过、为何跳过。

绝不要用普通 HTTP 客户端去抓 `bar.cnki.net/bar/download/order?...`：订单号绑定浏览器会话，直连只回 `来源应用不正确(01)`。

## 6. 汇报

每篇一行：题名、作者、来源、年份、落盘文件；最后写一句实际生效的检索字段与筛选组合，便于复现。