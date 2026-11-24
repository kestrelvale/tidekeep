# .pstack —— 这个项目的看板

一张卡一个 markdown 文件，路径 `<项目>/.pstack/board/<编号>-<slug>.md`。

- 卡头是 frontmatter（`id / kind / state / title / after / owner / scope / parent`），正文随便写。
- `kind`：`map` 地图、`bug` 缺陷、`idea` 想法、`task` 任务。
- `state`：`idea` 想法、`todo` 待办、`doing` 在做、`done` 完成、`dropped` 已废弃。
- `after: 3, 5` 表示要等第 3、5 号卡做完才能开工。
- `owner` 是认领人；同一个 scope 上的两张 `doing` 卡会在面板上标成并行冲突。

这些文件就是给人读、给人改的：直接编辑、`git diff` 里看得见、换机器拷目录就走。
面板每次都现读磁盘，不另存索引，所以手改完点一下「重读」就同步。
