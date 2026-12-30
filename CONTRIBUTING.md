# 贡献指南

感谢你愿意为 JWToolKits 出一份力。本项目是单文件网页工具集合，没有构建步骤，也没有 npm 依赖，贡献流程尽量保持简单。

## 开发环境

- 需要 Node.js 18 或更高版本，用于运行校验与测试脚本。
- 不需要安装任何 npm 依赖。
- 网页工具直接用浏览器打开即可，`file://` 下应当可以正常使用。

## 目录约定

- `webs/`：所有网页工具，一个工具一个 `.html`，平铺不建子目录。
- `tests/`：校验脚本与测试脚本。
- `cache/`：运行时缓存，内容不入库。
- `index.html`：工具首页，也是工具清单的唯一来源。

## 新增一个网页工具

1. 在 `webs/` 下新建一个 `.html` 文件，页面需要单文件自包含：内联 CSS 与 JavaScript，不引用外部 js/css，不依赖构建。
2. 在页面最上方（`<body>` 之后、页面原有内容之前）加入统一的站点导航条，固定包含以下四项：
   - `← 返回首页`
   - `GitHub 仓库`
   - `★ Star`
   - `AGPL-3.0 License`

   可直接复制下面的模板，并按页面配色调整 `.jw-nav` 的背景色与强调色：

   ```html
   <!-- JWToolKits 站点导航：返回首页 / 开源仓库 / Star / License -->
   <style>
       .jw-nav {
           position: relative;
           z-index: 1001;
           display: flex;
           flex-wrap: wrap;
           align-items: center;
           justify-content: flex-end;
           gap: 8px;
           padding: 8px 16px;
           background: #0e0e13;
           border-bottom: 1px solid #1c1c24;
           font-family: var(--font-ui, system-ui, sans-serif);
           font-size: 12px;
           line-height: 1;
       }
       .jw-nav a {
           display: inline-flex;
           align-items: center;
           gap: 4px;
           padding: 5px 10px;
           border: 1px solid #26262f;
           border-radius: 6px;
           color: #b9b4a8;
           text-decoration: none;
           transition: color .2s ease, border-color .2s ease, background .2s ease;
       }
       .jw-nav a:hover,
       .jw-nav a:focus-visible {
           color: #f5c518;
           border-color: #f5c518;
           background: rgba(245, 197, 24, .08);
           outline: none;
       }
       .jw-nav .jw-back { margin-right: auto; }
       .jw-nav .jw-star { color: #f5c518; border-color: rgba(245, 197, 24, .45); }
       .jw-nav .jw-license { color: #6b665e; }
   </style>
   <nav class="jw-nav" aria-label="JWToolKits 站点导航">
       <a class="jw-back" href="../index.html">← 返回首页</a>
       <a href="https://github.com/jiubook/JWToolKits" target="_blank" rel="noopener noreferrer">GitHub 仓库</a>
       <a class="jw-star" href="https://github.com/jiubook/JWToolKits" target="_blank" rel="noopener noreferrer">★ Star</a>
       <a class="jw-license" href="https://github.com/jiubook/JWToolKits/blob/main/LICENSE" target="_blank" rel="noopener noreferrer">AGPL-3.0 License</a>
   </nav>
   ```

3. 在 `index.html` 的 `window.TOOLS` 数组中登记新工具，`name`、`nameZh`、`desc`、`tags`、`href` 均为必填，`href` 与 `webs/` 下的文件名逐字符一致。
4. 运行校验：`node tests/verify-index.mjs`。
5. 用浏览器实际打开新页面一次，确认在 `file://` 下功能可用且控制台无报错。

## 页面规范

- 页面 `<title>` 统一为 `中文名 — 英文名 | JWToolKits`。
- `<head>` 需要带内联 SVG 的 favicon。
- 字体统一使用 `--font-ui` 系统字体栈，不引入 Web Font 或外部 CDN。
- 沿用现有配色 token：`--bg: #08080b`、`--accent: #f5c518`、`--font-ui`。
- 面向用户的文案使用简体中文；交互元素使用语义标签，并保证键盘可操作。
- 不在页面中引用其他仓库。
- 文件编码为 UTF-8 无 BOM，换行使用 LF。

## 校验与测试

改动完成后请运行对应命令：

| 改动范围 | 验证命令 |
| --- | --- |
| `index.html` 或 `webs/` 增删改 | `node tests/verify-index.mjs` |
| `tests/` 下的测试 | `node --test tests/bbcode-gradient.test.mjs` |
| 任意 `.html` 页面 | 用浏览器实际打开一次，确认无控制台报错、功能可用 |
| 纯文档或注释 | 检查链接与代码块围栏即可 |

## 提交与反馈

- 分支名建议使用 `feature/主题`、`fix/主题`、`docs/主题` 等格式。
- 提交信息使用 Conventional Commits 风格，说明清楚改了什么，例如：
  - `feat(web): 新增某某工具`
  - `fix(web): 修复某页面在窄屏下的布局`
  - `docs: 更新贡献指南`
- 一个关注点一个提交，不要把无关改动混在同一个 commit 中。
- 发现问题或有功能建议，请通过 GitHub Issue 反馈，并尽量附上涉及页面、复现步骤、浏览器版本和截图。

## 贡献的授权

本仓库以 GNU Affero General Public License v3.0（AGPL-3.0）发布。提交 PR / patch 即表示
你同意该贡献按同一协议授权（inbound = outbound）：版权仍归你，但不额外附加条款。

这条只覆盖「按本项目当前协议授权」，不含再许可为其他协议的授权。
