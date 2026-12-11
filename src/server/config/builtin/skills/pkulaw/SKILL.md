---
name: 北大法宝检索
description: Search PKUlaw by keyword across statutes, cases and journal articles, read a full text, and download it as PDF, Word or HTML.
---

# 北大法宝检索

## 0. 三条铁律

1. 只用 `open`、`read`、`click`。绝不用 `eval`：页面上的检索状态、结果分页、下载面板都由脚本驱动，一执行脚本就有面板消失或状态错乱的风险。页面的一切都用 `read` 观察。
2. 检索条件不要靠点页面上的「全文／标题」切换按钮去凑。那个按钮没有稳定名字，位置会随页面变动。字段和匹配方式一律写进 URL，见第 1 节。
3. 控件选择器是位置式的（`div:nth-of-type(N)`、`li:nth-of-type(N)`）。每点一次都要重新 `read` 拿新清单，绝不复用点击前拿到的索引。

## 1. 拼检索 URL

三个库各有自己的结果页，字段码和匹配方式放在查询串里：

```
https://www.pkulaw.com/law/chl?Keywords=<关键词>&SearchKeywordType=Fulltext&MatchType=Exact
https://www.pkulaw.com/case/pfnl?Keywords=<关键词>&SearchKeywordType=Fulltext&MatchType=Exact
https://www.pkulaw.com/journal/qikan?Keywords=<关键词>&SearchKeywordType=Fulltext&MatchType=Exact
```

- `SearchKeywordType`：`Fulltext` 全文、`Title` 标题。
- `MatchType`：`Exact` 精确、`Blur` 模糊。
- 关键词含空格或标点时做百分号编码；多个词用空格分隔，页面自己按「同篇」处理。

`/case`（不带 `pfnl`）给的是按参照级别分组的结果页，指导性案例、参考案例等各占一段，但分组页没有翻页器，只能看每组前几条。要完整翻页就用 `/case/pfnl`，它给的是不带分组的平铺列表，底下带 `ul.pagination`。要真实完整的判决书，走 `/case/pfnl`。

## 2. 结果页怎么读

`read` 之后，页面正文里依次是：检索框、左侧筛选树、若干分组标题（`指导性案例（6）` 这种）、每组的条目、分页器。

1. 每个条目一行题名加一行元信息。元信息被 plaintify 成纯文本，内容依次是文书类型、审理法院、案号、审结日期；法规是时效性、效力位阶、制定机关、发文字号、公布与施行日期。
2. 左侧筛选树（案由、参照级别、法院级别、审结年份等）只在结果页出现。要收紧范围时 `read` 拿控件清单，点筛选树里的 `li` 或 `a`，然后重新 `read`。筛选是叠加的，每点一次结果数都会变，位置索引也全部前移。
3. 翻页：平铺列表底部是 `ul.pagination`，点其中的页码或 `下一页`；期刊列表是 `.page` 里的 `上一页／下一页` 图标。翻页后同样要重新 `read`。

## 3. 进详情页

点条目题名进详情页。详情页地址形如：

```
/chl/<hash>.html   法规
/pfnl/<hash>.html  裁判文书
/gac/<hash>.html   指导性案例、典型案例
/qikan/<hash>.html 期刊论文
```

`read` 详情页得到的东西按库不同：

- 法规：标题、制定机关、发文字号、公布与施行日期、时效性、效力位阶，然后是正文各条。正文里夹杂的「法宝AI」小按钮、条下联想、关键词高亮框都属于噪声，不要把它们的文字当成法条内容。
- 裁判文书：先是案由、案号、审理法官、文书类型、审理法院、审结日期、权责关键词、刑罚，然后是「公诉机关／当事人／审理经过／本院查明／本院认为／裁判结果」这一整套完整结构。这才是完整的判决书，指导性案例那类摘要式文本不是。
- 期刊论文：标题、英文标题、作者、作者单位、期刊名称、年份、期号、页码、基金、摘要、关键词，然后是正文全篇。正文里的脚注标记和引注链接可以忽略。

## 4. 下载

详情页顶上有一个 `下载HTML`（`#pku-download-btn`），点它，HTML 落进下载目录。这是我们自己的脚本下载路径，拿到的就是过滤后的正文。

这个入口在 `read` 的 operable 清单里一定出现，直接点，不要先去找别的下载按钮。点完如实报告落盘文件；没有落盘就如实说没有。

不要用普通 HTTP 客户端去直连下载地址：这些都绑在浏览器会话上，直连只会回权限错误。

## 5. 汇报

每一条一行：题名、库别、作出机关或期刊、年份、落盘文件。最后写一句实际生效的检索字段、匹配方式与筛选组合，便于复现。被判为不相关、中途放弃的条目也要提一句放弃了什么、为什么。