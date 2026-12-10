import "@excalidraw/excalidraw/global";
import "@excalidraw/excalidraw/css";

import type {
  LayerCommand,
  LayerCommandResult,
  LayerPanelAppState,
  LayerPanelSnapshot,
} from "./components/LayerPanel/layerHost";

/** 主进程读取到的文件内容 */
interface DesktopFilePayload {
  path: string;
  name: string;
  content: string;
}

/** gm_hub 骰子输出消息 */
export interface DesktopDiceOutputMessage {
  id: string;
  text: string;
  /** ARGB32，与 gm_hub 的 Color.toARGB32() 对应 */
  colorValue: number;
}

/** preload 通过 contextBridge 暴露的原生文件 API */
interface ElectronAPI {
  getLaunchFile: () => Promise<string | null>;
  readFile: (filePath: string) => Promise<DesktopFilePayload>;
  writeFile: (
    filePath: string,
    content: string,
  ) => Promise<{ path: string; name: string }>;
  openFile: () => Promise<DesktopFilePayload | null>;
  saveFileDialog: (defaultName?: string) => Promise<string | null>;
  onDiceOutput: (
    callback: (messages: DesktopDiceOutputMessage[]) => void,
  ) => () => void;
  clearDiceOutput: () => Promise<{ ok: boolean }>;

  /** 把图层面板分离为独立窗口（仅桌面端） */
  detachLayerWindow: () => Promise<{ ok: boolean }>;
  /** 当前白板窗口是否已打开独立图层窗口 */
  isLayerWindowDetached: () => Promise<boolean>;
  /** 聚焦独立图层窗口 */
  focusLayerWindow: () => Promise<boolean>;
  onLayerWindowOpened: (callback: () => void) => () => void;
  onLayerWindowClosed: (callback: () => void) => () => void;
  pushLayerPanelState: (snapshot: LayerPanelSnapshot) => void;
  onLayerPanelStateRequest: (callback: () => void) => () => void;
  onLayerPanelCommand: (
    callback: (payload: { requestId: number; command: LayerCommand }) => void,
  ) => () => void;
  respondLayerPanelCommand: (
    requestId: number,
    payload: { result?: LayerCommandResult; error?: string },
  ) => void;
  onLayerPanelAppState: (
    callback: (patch: Partial<LayerPanelAppState>) => void,
  ) => () => void;
  onLayerPanelScrollTo: (callback: (elementId: string) => void) => () => void;
  requestLayerPanelState: () => void;
  onLayerPanelState: (
    callback: (snapshot: LayerPanelSnapshot) => void,
  ) => () => void;
  runLayerPanelCommand: (command: LayerCommand) => Promise<LayerCommandResult>;
  updateLayerPanelAppState: (patch: Partial<LayerPanelAppState>) => void;
  scrollLayerToContent: (elementId: string) => void;
  closeLayerWindow: () => Promise<{ ok: boolean }>;
}

declare global {
  interface Window {
    __EXCALIDRAW_SHA__: string | undefined;
    electronAPI?: ElectronAPI;
  }
}
