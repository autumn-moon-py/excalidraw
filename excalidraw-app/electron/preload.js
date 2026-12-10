const { contextBridge, ipcRenderer } = require("electron");

const subscribe = (channel, callback) => {
  const listener = (_event, payload) => callback(payload);
  ipcRenderer.on(channel, listener);
  return () => ipcRenderer.removeListener(channel, listener);
};

// 暴露给渲染进程的最小文件 API，避免开启 nodeIntegration
contextBridge.exposeInMainWorld("electronAPI", {
  getLaunchFile: () => ipcRenderer.invoke("excalidraw:get-launch-file"),
  readFile: (filePath) => ipcRenderer.invoke("excalidraw:read-file", filePath),
  writeFile: (filePath, content) =>
    ipcRenderer.invoke("excalidraw:write-file", filePath, content),
  openFile: () => ipcRenderer.invoke("excalidraw:open-dialog"),
  saveFileDialog: (defaultName) =>
    ipcRenderer.invoke("excalidraw:save-dialog", defaultName),
  onDiceOutput: (callback) => subscribe("excalidraw:dice-output", callback),
  clearDiceOutput: () => ipcRenderer.invoke("excalidraw:dice-output-clear"),

  // ---- 独立图层窗口：白板窗口侧 ----
  detachLayerWindow: () => ipcRenderer.invoke("excalidraw:layer-detach"),
  isLayerWindowDetached: () => ipcRenderer.invoke("excalidraw:layer-is-open"),
  focusLayerWindow: () => ipcRenderer.invoke("excalidraw:layer-focus"),
  onLayerWindowOpened: (callback) =>
    subscribe("excalidraw:layer-detached-opened", callback),
  onLayerWindowClosed: (callback) =>
    subscribe("excalidraw:layer-detached-closed", callback),
  pushLayerPanelState: (snapshot) =>
    ipcRenderer.send("excalidraw:layer-state-push", snapshot),
  onLayerPanelStateRequest: (callback) =>
    subscribe("excalidraw:layer-state-request", callback),
  onLayerPanelCommand: (callback) =>
    subscribe("excalidraw:layer-command-request", callback),
  respondLayerPanelCommand: (requestId, payload) =>
    ipcRenderer.send("excalidraw:layer-command-result", {
      requestId,
      ...payload,
    }),
  onLayerPanelAppState: (callback) =>
    subscribe("excalidraw:layer-appstate", callback),
  onLayerPanelScrollTo: (callback) =>
    subscribe("excalidraw:layer-scroll", callback),

  // ---- 独立图层窗口：图层窗口侧 ----
  requestLayerPanelState: () =>
    ipcRenderer.send("excalidraw:layer-state-request"),
  onLayerPanelState: (callback) =>
    subscribe("excalidraw:layer-state", callback),
  runLayerPanelCommand: (command) =>
    ipcRenderer.invoke("excalidraw:layer-command", command),
  updateLayerPanelAppState: (patch) =>
    ipcRenderer.send("excalidraw:layer-appstate", patch),
  scrollLayerToContent: (elementId) =>
    ipcRenderer.send("excalidraw:layer-scroll", elementId),
  closeLayerWindow: () => ipcRenderer.invoke("excalidraw:layer-close"),
});
