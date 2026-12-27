# Web of Science 核心集（WoS）

> 特别说明：WoS是一定要登录才能使用的，没有根据IP自动登录的环节，因此必须让用户手动登录。一旦发现人机验证，也必须立刻停下来（发现之后不做任何操作），通知用户过人机验证。
> 不允许将browser的read target设置为main！

## 1. 检索

复杂检索式只能在高级检索页写，其他入口都拼不出检索式：

```
https://www.webofscience.com/wos/woscc/advanced-search
```

- 检索式必须填进 Query Preview 的 textarea（`[name="search"]`）。同一页上还另有一个 `[name="search-main-box"]`，那个是构建器，填词后点 `[aria-label="Query editor"]` 里的按钮只会把内容包成 `ALL=(...)` 塞进 textarea，不是要的检索式。
- 填完 textarea 后，operable 清单会新长出 `[aria-label="Search"]` 和 `[aria-label="Add to history"]`，点前者才真正执行；点 Query editor 那个按钮页面不动。
- 字段标签在页面下方 Field Tags 区全列出来了：`TS=` 主题、`TI=` 篇名、`AB=` 摘要、`AU=` 作者、`AK=` 作者关键词、`KP=` 关键词扩展、`SO=` 刊名、`DO=` DOI、`PY=` 出版年、`SU=` 研究方向、`WC=` WoS 学科类别、`AD=` 地址、`FO=` 基金、`FU=` 基金编号。布尔用 `AND/OR/NOT`，`*` 通配，双引号包裹短语。双引号短语是严格词序，拼得太死会零命中，先放宽再收窄。
- 检索式不能写进 URL：`general-summary?q=` 直接打开报 Invalid query，再塞上 `db=`、`timespan=` 参数服务端直接 500。每次检索都从高级检索页走。
- 核心集：页面默认就是 `Select database Web of Science Core Collection` 与 `selectEdition All`，不用动；结果页标题行写 `N results from Web of Science Core Collection` 即确认。唯一会把结果扩到其他库的控件是 `Filter by Add results from other databases`，别碰。

## 2. 筛选

左侧分组是带命中计数的复选框，标签形如 `Article, 1,430`、`2026, 732`。计数跟着检索式变，选择器只能按当次 `read` 到的 aria-label 或位置 id 去点，不能缓存。分组默认只显示前几个选项，展开用 `[aria-label="See all Publication Years"]`、`[aria-label="See all Document Types"]`。

勾选不生效。点掉一个复选框后结果数与列表纹丝不动，该组标题行会多出 `Exclude` 与 `Refine` 两个按钮；必须再点 Refine（如 `#filter-section-DT > div > div > div > button:nth-of-type(3)`，年份组是 `#filter-section-PY` 同位置）才真正过滤。一次只勾一个，勾完立刻 Refine。

Refine 后页面顶部多出一行已生效条件（`Document Types: Review Article . Click to remove this refinement...`）和 `Clear all`，同时整个 operable 清单的选择器整体作废：已勾选项的选中态被清掉，组内剩余选项与位置 id 全部重排，年份组的计数也跟着变。每次 Refine 或翻页后都必须重新 `read`，旧选择器一律作废。

## 3. 翻页

每页默认 50 条。翻页器在顶部和底部各有一整套，形状一致，只是前缀不同：

- 上一页 / 下一页：`[aria-label="Top Prev Page"]`、`[aria-label="Top Next Page"]`（底部为 `Bottom ...`）。
- 当前页码框：`#snNextPageTop`、`#snNextPageBottom`，aria-label 带当前页数字（`Top Page Number 2`），翻页后随之改变。
- 总页数在页码框旁边的 `span.end-page` 里，aria-label 里没有总页数。

页码框填数字不会跳页，必须回车提交才算，而本 SKILL 不允许写操作与按键，所以翻页只能逐页点 Next Page，没有其他跳页手段。

结果列表是虚拟滚动：一页 50 条刚翻出来时 DOM 里只有 20 条上下，往下滚才继续渲染，滚到才满。因此按需滚动，需要翻到更靠后的条目时再反复下滚，看到条目出现为止；不需要时不要滚。翻页后同样如此。

## 4. 详情页

结果条目的标题链接不要点 operable 里那个同名 `<a>`，位置型选择器经常指到外链上。从结果页 markdown 的标题链接里取 `full-record/WOS:xxx` 地址，直接 `open` 它。

详情页能拿到：作者与机构、出版年月、Early Access、索引日期、文献类型、关键词、分类/研究方向、基金、被引次数、通讯地址、参考文献数。

WoS 是索引库，站内没有全文，也没有下载入口：operable 层面只有 `Export`、`Add to marked list` 与邮箱链接。页面上能进全文的地方只有 `ProQuest Full Text on Web of Science` 和 `Free Submitted Article From Repository` 这类外链，不保证存在。打开详情页取元数据即可，没有全文入口的条目如实说明。

## 5. 汇报

每条一行：题名、作者、来源（刊名或会议）、年份、WoS 入藏号或详情页地址。末尾附一句实际生效的检索式与筛选组合，便于复现。放弃的条目也说明放弃了什么、为什么。
