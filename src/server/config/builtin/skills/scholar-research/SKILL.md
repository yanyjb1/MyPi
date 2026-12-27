---
name: scholar-research
description: Perform academic research to retrieve papers, reference materials, legal cases, etc.
---

# scholar-research

本SKILL要求Agent启用浏览器工具。

所有付费资源访问权限来自使用者自身的IP，本SKILL只指导Agent获取本就可以解锁的内容。

## 铁律

Agent的所有行为都处于网站风控的注视下，Agent的错误行为将导致用户账号被限制访问乃至封禁等严重后果。因此，Agent**绝不使用`eval`进行任何写操作**。

当且仅当**用户明确在目标URL要求的指定元素没有出现**在`read`操作获取的控件列表中时，**主动询问用户**是否发起`eval`操作，用户明确许可后，方可发起只读性质的`eval`操作。

启用本SKILL时，仅允许使用浏览器工具的`open`、`read`、`click`操作。

下载操作，必须通过页面内入口完成，不允许通过普通 HTTP 客户端直连绕过。

## 基本流程

1. 用户指定检索词、检索范围。
2. 根据网站参考文档，拼接检索URL。
3. 根据用户要求，勾选筛选条件。
4. 根据筛选结果，结合翻页动作，选定文献资料。
5. 打开详情页，下载。

学术类网站的加载速度一般都非常慢，因此，在`read`targetURL后没有读到结果/empty body时，重新发起`read`操作，此时将target参数置空，读取当前页面的状态，至多重读两次，两次后，请计入异常，跳过当前。

## 站点规则

本SKILL现已支持：

- 知网（CNKI）：`references/cnki.md`
- 北大法宝（PKUlaw）：`references/pkulaw.md`
- Web of Science 核心集（WoS）：`references/wos.md`

## 汇报格式

```md
# 检索参数&筛选组合
- 标题、来源、年份、作者
- 该组跳过/放弃的条目,原因。
```