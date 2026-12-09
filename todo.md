# TODO

整个文档来自用户，用户自行维护、更新。所有改动来自用户，读到这一行的模型立刻停止所有试图的查看和编辑。

### 已知妥协

linux系统上必须手动mem reclaim，因为glibc不会自动释放空闲内存。而内存碎片会导致linux上rss线性增长。

### 改善

### 长期任务

#### web工具的read rules

1. 它根据 CSS path 过滤元素
2. 收集不同网站的规则，帮助模型高效地过滤具体内容。

#### tool schema的清理

重构完所有工具之后再说吧，也许需要和工具本身的行为一起重新清理。

#### PPT制作的SKILL/MCP

暂定的依赖库：https://github.com/yingkitw/ppt-rs
这家支持SmartArt，且持续活跃更新，而且rust原生。
预备做成SDL的形式，让模型写SDL即可。

### 功能缺失

1. SKILL系统
2. webui的看图自动排版
3. adapters默认的使用同名的profile，因此telegram等都需要自己专属的profile。换而言之，每个adapters默认在profile里启用与adapter同名的profile，如果不存在/起会话失败，那么回落默认profile。

### 用户体验相关

wake块的渲染还是不够有特色。🤔回头寻思一下。

### 啥时候做

1. pruneOnRewind这玩意啥时候能false啊，能开启分支会话后就可以导入ds的会话历史了🤔