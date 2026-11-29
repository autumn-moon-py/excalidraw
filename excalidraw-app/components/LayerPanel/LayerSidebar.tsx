import { Sidebar } from "@excalidraw/excalidraw";
import { useExcalidrawSetAppState } from "@excalidraw/excalidraw/components/App";
import { useUIAppState } from "@excalidraw/excalidraw/context/ui-appState";

import React, { useEffect, useRef, useState } from "react";

import type { ExcalidrawImperativeAPI } from "@excalidraw/excalidraw/types";

import { LayerPanel } from "./LayerPanel";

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

/** 顶部右上角入口按钮 */
export const LayerSidebarTrigger: React.FC = () => (
  <Sidebar.Trigger
    name={LAYERS_SIDEBAR_NAME}
    tab={LAYERS_TAB}
    title="图层"
    icon={layersIcon}
  />
);

/** 图层面板侧栏：记忆停靠/宽度/打开状态，支持拖拽调整宽度 */
export const LayerSidebar: React.FC<{
  excalidrawAPI: ExcalidrawImperativeAPI | null;
}> = ({ excalidrawAPI }) => {
  const appState = useUIAppState();
  const setAppState = useExcalidrawSetAppState();
  const [docked, setDocked] = useState(() => readFlag(DOCKED_STORAGE_KEY));
  const [width, setWidth] = useState<number | null>(readStoredWidth);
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
      setAppState({
        openSidebar: { name: LAYERS_SIDEBAR_NAME, tab: LAYERS_TAB },
      });
    }
  }, [excalidrawAPI, appState.openSidebar, setAppState]);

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
      {excalidrawAPI ? <LayerPanel excalidrawAPI={excalidrawAPI} /> : null}
    </Sidebar>
  );
};
