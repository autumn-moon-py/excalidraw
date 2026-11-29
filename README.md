# Excalidraw 桌面版

Excalidraw 定制仓库。同一套代码产出 Web 与 Electron 桌面端，桌面端为纯文件模式。

## 功能

- 画布：Excalidraw 全部绘制能力
- 图层面板（`Ctrl+L`）：树形层级、搜索、显隐、锁定、改名、拖拽换组/换画框/调层级、编组、复制
- 桌面端：双击 `.excalidraw` 打开，`Ctrl+S` 保存回原文件，不写浏览器缓存
- 骰子输出：gm_hub 经本地 HTTP 桥接推送，右下角浮层展示，可一键清空
- 帮助面板：`Shift+?`

## 环境

- Node >= 18
- Yarn 1.22.22

## 开发

```powershell
yarn
yarn start
```

访问 http://localhost:3002。

## 构建

Web：

```powershell
yarn build
```

产物在 `excalidraw-app/build/`。

桌面端：

```powershell
$env:VITE_APP_PLATFORM="electron"
yarn --cwd ./excalidraw-app electron:build
yarn --cwd ./excalidraw-app electron:pack
```

产物在 `excalidraw-app/dist-electron/`，含 NSIS 安装包与 portable 版。

`VITE_APP_PLATFORM=electron` 必带。缺省时资源使用绝对路径，Electron 以 `file://` 加载会白屏。

脚本：

- `build-web.bat`：构建前端
- `更新程序.bat`：递增版本号、构建、打包、静默安装到本机（`%LOCALAPPDATA%\Programs\Excalidraw`）

## 校验

```powershell
yarn test:typecheck
yarn test
yarn test:code
```

## 目录

```
excalidraw-app/        应用壳、Electron 主进程、定制组件
  electron/            主进程、preload、骰子输出 HTTP 桥接
  components/          LayerPanel、DiceOutputPanel 等
packages/excalidraw/   画布核心库
packages/element/      元素模型与几何
packages/common/       通用工具
packages/math/         数学工具
```

## 骰子输出桥接

桌面端监听 `127.0.0.1:45870`：

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| GET | `/dice-output/health` | 返回 `{ ok, count }` |
| POST | `/dice-output/message` | 推送消息 |
| POST | `/dice-output/clear` | 清空所有窗口 |

`/dice-output/message` 请求体：

```json
{
  "id": "可选，字符串",
  "text": "必填，最长 2000 字",
  "colorValue": "可选，ARGB 整数，默认 0xffffffff"
}
```
