# 项目约定与踩坑记录

## 桌面端（Electron）构建

**必须带 `VITE_APP_PLATFORM=electron` 环境变量构建**，否则 `vite.config.mts` 会使用 `base: "/"`，产物 `build/index.html` 引用 `/assets/...` 绝对路径；Electron 以 `file://` 加载时会去系统盘根目录找资源，表现为**整窗白屏（一片空白）**。

正确流程（PowerShell）：

```powershell
$env:VITE_APP_PLATFORM="electron"
yarn --cwd ./excalidraw-app electron:build
yarn --cwd ./excalidraw-app electron:pack
```

注意：

- `electron:pack` 只执行 electron-builder 打包，**不会重新构建前端**；改完代码必须先 `electron:build`。
- 根目录 `build-exe.bat` 目前只调用 `electron:pack`，不能替代完整构建。
- 构建后校验 `excalidraw-app/build/index.html` 中的脚本路径必须是相对路径 `./assets/index-*.js`，出现 `/assets/...` 即说明缺少上述环境变量。
- 桌面端产物目录：`excalidraw-app/dist-electron/`。

## 版本号与静默安装

- 版本号只维护在 `excalidraw-app/package.json` 的 `version` 字段。
- 静默安装（NSIS）：

```powershell
Start-Process -FilePath "excalidraw-app\dist-electron\Excalidraw Setup <版本>.exe" -ArgumentList "/S" -Wait
```

- 安装位置：`%LOCALAPPDATA%\Programs\Excalidraw\Excalidraw.exe`，用 `VersionInfo.ProductVersion` 校验实际安装版本。
- 重新打包同一版本可能导致安装器跳过覆盖，修复重发时请递增版本号。

## 桌面端状态持久化

Electron 下 `LocalData.persistAppStateLocally = false`，`appState` **不会**写入 localStorage。需要持久化的状态分两类处理：

- **随白板文件走**：加到 `packages/excalidraw/appState.ts` 的 `APP_STATE_STORAGE_CONF`（`export: true`），并在 `packages/excalidraw/data/restore.ts` 对缺字段/非法值做回退，否则旧文件打开会拿到 `undefined`。现有字段：`groupNames`、`collapsedLayerGroups`。
- **仅本机 UI 偏好**：单独使用 localStorage 键。图层面板使用 `excalidraw-layers-docked`、`excalidraw-layers-width`、`excalidraw-layers-open`、`excalidraw-layers-scroll`。

## 图层面板

入口：画布右上角的 `Sidebar.Trigger`（`LayerSidebarTrigger`），快捷键 `Ctrl+L`（在 `excalidraw-app/App.tsx` 内监听）。

代码在 `excalidraw-app/components/LayerPanel/`：

- `layers.ts`：数据层，负责建树与所有元素操作（显隐、锁定、改名、删除、拖拽重排/换组/换画框、编组/解组、复制）。每个操作只调用一次 `updateScene`，一次拖拽只产生一条撤销记录。
- `LayerPanel.tsx`：交互层，包含搜索、折叠、多选、键盘导航、右键菜单、拖拽落点判定，行数超过 150 时启用窗口化渲染。
- `LayerSidebar.tsx`：侧栏容器，负责停靠、拖拽宽度、打开状态记忆。

树结构约定：

- 面板自上而下 = 画布从最上层到最下层；画框只能位于顶层。
- 形状内的绑定文字跟随容器，不单独成行。
- 元素带分组时归入最内层分组，外层分组再挂到更外层分组或所在画框。
- 折叠状态存 `appState.collapsedLayerGroups`，分组名存 `appState.groupNames`，两者都随文件导出。

## 骰子输出面板

桌面端右下角浮层，消息由 gm_hub 通过本地桥接推送到主进程：

- HTTP 桥接监听 `http://127.0.0.1:45870`：`GET /dice-output/health`、`POST /dice-output/message`、`POST /dice-output/clear`。
- 渲染进程的清空按钮走 IPC `excalidraw:dice-output-clear`，主进程清空缓存后向所有窗口广播空数组。
- 面板整体 `pointer-events: none`，只有清空按钮单独放行；面板在 `.excalidraw` 作用域之外，滚动条样式需在 `DiceOutputPanel.scss` 内单独设置。

## 帮助面板

`Shift+?` 打开。内容为 `packages/excalidraw/components/HelpDialog.tsx` 中硬编码的中文分组（上手步骤 + 画布/元素/编辑/排列/图层/视图/文件），不走 i18n；调整快捷键或图层操作时需同步该文件。

## 提交前校验

- 类型检查：`yarn test:typecheck`
- 单文件风格检查：`npx eslint --max-warnings=0 <文件路径>`
- 未经用户明确授权，禁止执行任何 git 写操作。
