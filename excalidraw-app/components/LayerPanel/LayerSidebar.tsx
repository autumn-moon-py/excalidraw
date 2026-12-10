import { Sidebar } from "@excalidraw/excalidraw";
import {
  useExcalidrawElements,
  useExcalidrawSetAppState,
} from "@excalidraw/excalidraw/components/App";
import { useUIAppState } from "@excalidraw/excalidraw/context/ui-appState";

import React, { useEffect, useMemo, useRef, useState } from "react";

import type {
  AppState,
  ExcalidrawImperativeAPI,
} from "@excalidraw/excalidraw/types";

import { LayerPanel } from "./LayerPanel";
import {
  LayerPanelHostContext,
  pickLayerPanelAppState,
  runLayerCommand,
} from "./layerHost";

import type { LayerPanelHost } from "./layerHost";

export const LAYERS_SIDEBAR_NAME = "layers";
export const LAYERS_TAB = "layers";

// 面板自身的 UI 偏好用 localStorage 记忆（不跟文件走）
const DOCKED_STORAGE_KEY = "excalidraw-layers-docked";
const WIDTH_STORAGE_KEY = "excalidraw-layers-width";
const OPEN_STORAGE_KEY = "excalidraw-layers-open";
const MIN_WIDTH = 240;

const readStoredWidth = (): number | null => {
  try {
    const value = Number(window.localStorage.getItem(WIDTH_STORAGE_KEY));
    return Number.isFinite(value) && value >= MIN_WIDTH ? value : null;
  } catch {
    return null;
  }
};

const readFlag = (key: string) => {
  try {
    return window.localStorage.getItem(key) === "1";
  } catch {
    return false;
  }
};

const writeFlag = (key: string, value: boolean) => {
  try {
    window.localStorage.setItem(key, value ? "1" : "0");
  } catch {
    // 忽略存储失败
  }
};

export const layersIcon = (
  <svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true">
    <path
      d="M12 3l9 5-9 5-9-5 9-5zM3 13l9 5 9-5"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.6"
      strokeLinecap="round"
      strokeLinejoin="round"
    />
  </svg>
);

/** 顶部右上角入口按钮；面板已分离时点击只聚焦独立窗口 */
export const LayerSidebarTrigger: React.FC = () => {
  const [detached, setDetached] = useState(false);

  useEffect(() => {
    const api = window.electronAPI;
    if (!api) {
      return;
    }
    let cancelled = false;
    api.isLayerWindowDetached().then((value) => {
      if (!cancelled) {
        setDetached(value);
      }
    });
    const offOpened = api.onLayerWindowOpened(() => setDetached(true));
    const offClosed = api.onLayerWindowClosed(() => setDetached(false));
    return () => {
      cancelled = true;
      offOpened();
      offClosed();
    };
  }, []);

  if (detached) {
    return (
      <label
        title="图层（已分离到独立窗口）"
        className="sidebar-trigger__label-element"
      >
        <input
          type="checkbox"
          className="ToolIcon_type_checkbox"
          checked={false}
          aria-label="图层（已分离到独立窗口）"
          onChange={() => {
            void window.electronAPI?.focusLayerWindow();
          }}
        />
        <div className="sidebar-trigger">{layersIcon}</div>
      </label>
    );
  }

  return (
    <Sidebar.Trigger
      name={LAYERS_SIDEBAR_NAME}
      tab={LAYERS_TAB}
      title="图层"
      icon={layersIcon}
    />
  );
};

/** 图层面板侧栏：记忆停靠/宽度/打开状态，支持拖拽调整宽度与分离为独立窗口 */
export const LayerSidebar: React.FC<{
  excalidrawAPI: ExcalidrawImperativeAPI | null;
}> = ({ excalidrawAPI }) => {
  const appState = useUIAppState();
  const elements = useExcalidrawElements();
  const setExcalidrawAppState = useExcalidrawSetAppState();
  const [docked, setDocked] = useState(() => readFlag(DOCKED_STORAGE_KEY));
  const [width, setWidth] = useState<number | null>(readStoredWidth);
  // 面板是否已分离到独立窗口（此时主窗口不再显示侧栏）
  const [detached, setDetached] = useState(false);
  // 分离前侧栏是打开的，关闭独立窗口后要恢复
  const reopenAfterDetachRef = useRef(false);
  const sidebarRef = useRef<HTMLDivElement>(null);
  const restoredOpenRef = useRef(false);

  useEffect(() => {
    writeFlag(DOCKED_STORAGE_KEY, docked);
  }, [docked]);

  useEffect(() => {
    if (width) {
      try {
        window.localStorage.setItem(WIDTH_STORAGE_KEY, String(width));
      } catch {
        // 忽略存储失败
      }
    }
  }, [width]);

  // 恢复上次是否打开图层面板
  useEffect(() => {
    if (restoredOpenRef.current || !excalidrawAPI) {
      return;
    }
    restoredOpenRef.current = true;
    if (readFlag(OPEN_STORAGE_KEY) && !appState.openSidebar) {
      setExcalidrawAppState({
        openSidebar: { name: LAYERS_SIDEBAR_NAME, tab: LAYERS_TAB },
      });
    }
  }, [excalidrawAPI, appState.openSidebar, setExcalidrawAppState]);

  // 注意：必须等恢复逻辑跑过一次再写回，否则启动时会把上次的 "1" 覆盖成 "0"
  useEffect(() => {
    if (!restoredOpenRef.current) {
      return;
    }
    writeFlag(
      OPEN_STORAGE_KEY,
      appState.openSidebar?.name === LAYERS_SIDEBAR_NAME,
    );
  }, [appState.openSidebar, excalidrawAPI]);

  // 同步独立窗口状态；关闭独立窗口后按需恢复侧栏
  useEffect(() => {
    const api = window.electronAPI;
    if (!api) {
      return;
    }
    let cancelled = false;
    api.isLayerWindowDetached().then((value) => {
      if (!cancelled) {
        setDetached(value);
      }
    });
    const offOpened = api.onLayerWindowOpened(() => setDetached(true));
    const offClosed = api.onLayerWindowClosed(() => {
      setDetached(false);
      if (reopenAfterDetachRef.current) {
        reopenAfterDetachRef.current = false;
        setExcalidrawAppState({
          openSidebar: { name: LAYERS_SIDEBAR_NAME, tab: LAYERS_TAB },
        });
      }
    });
    return () => {
      cancelled = true;
      offOpened();
      offClosed();
    };
  }, [setExcalidrawAppState]);

  // 内嵌形态的宿主：直接操作白板窗口里的 excalidrawAPI
  const host = useMemo<LayerPanelHost>(() => {
    const api = excalidrawAPI;
    return {
      elements,
      appState: pickLayerPanelAppState(appState),
      setAppState: (patch) => {
        if (typeof patch === "function") {
          setExcalidrawAppState((prev) => patch(prev) as AppState);
        } else {
          setExcalidrawAppState(patch as AppState);
        }
      },
      toast: (message) => api?.setToast({ message }),
      scrollToContent: (id) => {
        api?.scrollToContent(id, { fitToContent: false, animate: true });
      },
      command: async (command) => (api ? runLayerCommand(api, command) : {}),
    };
  }, [elements, appState, setExcalidrawAppState, excalidrawAPI]);

  const detachToWindow = () => {
    const api = window.electronAPI;
    if (!api) {
      return;
    }
    reopenAfterDetachRef.current =
      appState.openSidebar?.name === LAYERS_SIDEBAR_NAME;
    void api.detachLayerWindow().then((result) => {
      if (!result.ok) {
        return;
      }
      setDetached(true);
      setExcalidrawAppState({ openSidebar: null });
    });
  };

  const startResize = (event: React.MouseEvent) => {
    event.preventDefault();
    event.stopPropagation();
    const rect = sidebarRef.current?.getBoundingClientRect();
    if (!rect) {
      return;
    }
    const startX = event.clientX;
    const startWidth = rect.width;
    const maxWidth = Math.max(MIN_WIDTH, window.innerWidth - 160);
    const onMove = (moveEvent: MouseEvent) => {
      const next = Math.min(
        Math.max(startWidth + (startX - moveEvent.clientX), MIN_WIDTH),
        maxWidth,
      );
      setWidth(Math.round(next));
    };
    const onUp = () => {
      window.removeEventListener("mousemove", onMove);
      window.removeEventListener("mouseup", onUp);
      document.body.classList.remove("layer-sidebar-resizing");
    };
    document.body.classList.add("layer-sidebar-resizing");
    window.addEventListener("mousemove", onMove);
    window.addEventListener("mouseup", onUp);
  };

  return (
    <Sidebar
      name={LAYERS_SIDEBAR_NAME}
      className="layer-sidebar"
      docked={docked}
      onDock={setDocked}
      ref={sidebarRef}
      style={width ? { width: `${width}px` } : undefined}
    >
      <div
        className="layer-sidebar__resize"
        onMouseDown={startResize}
        aria-hidden="true"
      />
      <Sidebar.Header />
      {excalidrawAPI ? (
        <LayerPanelHostContext.Provider value={host}>
          <LayerPanel
            toolbar={
              window.electronAPI && !detached ? (
                <button
                  type="button"
                  onClick={detachToWindow}
                  title="把图层面板分离到独立窗口"
                >
                  独立窗口
                </button>
              ) : null
            }
          />
        </LayerPanelHostContext.Provider>
      ) : null}
    </Sidebar>
  );
};
