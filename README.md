# Novel Studio

个人小说管理桌面应用、Novel MCP 和 Novel Writing Skill。工作台支持分卷规划、角色认知核对、物品流转回放、伏笔提醒和改稿影响分析。Codex 根据作者的委托创作，桌面端可离线使用。

![暗色工作台](novel-studio/docs/暗色编辑器.png)

## 在另一台电脑使用

仓库包含程序源码、创作 Skill 和工程文档。新电脑的 Codex 需要登录自己的账号，并在当地配置一次服务。私人作品请另行迁移。

### 方式一　使用编译好的程序

1. 登录 GitHub，进入 [Actions 构建记录](https://github.com/1907670605/shu/actions/workflows/portable.yml)，选 main 分支的一次成功构建，在 Artifacts 下下载适合自己系统的 portable 文件。构建目标有 Apple Silicon Mac、Windows x64、Ubuntu 24.04 x64。构建产物有保存期限。
2. 解开外层 ZIP，核对里面的 .sha256，再解开内层压缩包。将整套文件放在长期使用的位置。进入其中的 `novel-studio` 目录，运行 `python3 scripts/install_codex.py --mode read-write`。Windows 可用 `py -3` 代替 `python3`。只用桌面端可以跳过这一步。
3. 在 Codex 中打开脚本最后输出的工作区根目录，信任项目后新建会话。

### 方式二　从源码构建

先按[部署说明](novel-studio/docs/部署.md)准备 Git、Node.js 24、Rust stable、Python 3.9 或以上，以及对应系统的编译工具。macOS 和 Linux 用终端，Windows 用 Git Bash。

```sh
git clone https://github.com/1907670605/shu.git
cd shu
bash setup.sh --read-write
```

安装脚本构建桌面端与 MCP，检查服务，生成本机项目级 `.codex/config.toml`，并在 `.agents/skills/` 下安装小说写作 `novel-writing`、故事创作原则 `story-principles`、旁白 `novel-narration` 和人物情绪 `novel-emotion`。不修改全局配置。只允许查询时使用 `bash setup.sh --read-only`，这也是省略权限参数时的默认行为。读写授权覆盖此书库里的所有作品。

用 Codex 打开 **shu 根目录**，信任项目并新建会话。可以先说“请用 novel-manager 检查连接状态，列出本机书架，暂时不要修改作品”。若装有 Codex CLI，也可在根目录执行 `codex mcp get novel-manager` 核对配置。后续升级先保存作品、退出程序并关闭使用该服务的会话，然后在根目录执行 `git pull --ff-only` 和同一条安装命令。

## 迁移小说

在原电脑的“备份与导出”中为每本书创建完整备份。通过私人渠道把 `.bak` 复制到新电脑。在新电脑书架选择“迁移作品”，放入提示的 Inbox 目录并导入。核对章节、字数和历史版本后再继续写作。两台电脑的稿件不会自动同步。请勿把书库、原稿、备份、模型权重或本机配置提交到公开仓库。

## 更多资料

- [桌面使用与开发](novel-studio/README.md)
- [平台依赖、模型与部署说明](novel-studio/docs/部署.md)
- [工程文档](工程管理)
- [V2 交付范围和验证记录](工程管理/08-V2升级与验证.md)
