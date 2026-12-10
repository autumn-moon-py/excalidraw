/**
 * 独立图层窗口入口。
 *
 * 只在 Electron 桌面端使用：主窗口通过 `?layerWindow=1` 打开本页面，
 * 页面本身不含画布，只渲染图层面板；数据由主窗口推送，操作以命令形式回传。
 */
import React, {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";

import "@excalidraw/excalidraw/css/styles.scss";

import { LayerPanel } from "./components/LayerPanel/LayerPanel";
import {
  EMPTY_LAYER_APP_STATE,
  LayerPanelHostContext,
} from "./components/LayerPanel/layerHost";

import "./LayerWindowApp.scss";

import type {
  LayerPanelHost,
  LayerPanelSnapshot,
} from "./components/LayerPanel/layerHost";

const LayerWindowApp = () => {
  const [snapshot, setSnapshot] = useState<LayerPanelSnapshot | null>(null);
  const [toast, setToast] = useState<string | null>(null);
  const toastTimerRef = useRef<number | null>(null);

  const showToast = useCallback((message: string) => {
    setToast(message);
    if (toastTimerRef.current) {
      window.clearTimeout(toastTimerRef.current);
    }
    toastTimerRef.current = window.setTimeout(() => {
      setToast(null);
      toastTimerRef.current = null;
    }, 1800);
  }, []);

  useEffect(() => {
    const api = window.electronAPI;
    if (!api) {
      return;
    }
    const offState = api.onLayerPanelState((next) => {
      setSnapshot(next);
      if (next.title) {
        document.title = `图层 - ${next.title}`;
      }
    });
    // 页面加载完成后主动索要一次快照，避免错过主窗口的推送
    api.requestLayerPanelState();
    return offState;
  }, []);

  useEffect(() => {
    return () => {
      if (toastTimerRef.current) {
        window.clearTimeout(toastTimerRef.current);
      }
    };
  }, []);

  const appState = snapshot?.appState ?? EMPTY_LAYER_APP_STATE;

  const host = useMemo<LayerPanelHost>(
    () => ({
      elements: snapshot?.elements ?? [],
      appState,
      setAppState: (patch) => {
        const nextPatch = typeof patch === "function" ? patch(appState) : patch;
        const merged = { ...appState, ...nextPatch };
        setSnapshot((prev) => (prev ? { ...prev, appState: merged } : prev));
        void window.electronAPI?.updateLayerPanelAppState(nextPatch);
      },
      toast: showToast,
      scrollToContent: (id) => {
        void window.electronAPI?.scrollLayerToContent(id);
      },
      command: async (command) => {
        const api = window.electronAPI;
        if (!api) {
          return {};
        }
        try {
          return await api.runLayerPanelCommand(command);
        } catch (error) {
          showToast(`图层操作失败：${(error as Error).message}`);
          return {};
        }
      },
    }),
    [snapshot?.elements, appState, showToast],
  );

  return (
    <div className="layer-window excalidraw">
      {window.electronAPI ? null : (
        <div className="layer-window__hint">独立图层窗口仅在桌面端可用</div>
      )}
      <div className="layer-window__body">
        <LayerPanelHostContext.Provider value={host}>
          <LayerPanel
            toolbar={
              <button
                type="button"
                onClick={() => {
                  void window.electronAPI?.closeLayerWindow();
                }}
                title="收回主窗口的图层面板"
              >
                收回
              </button>
            }
          />
        </LayerPanelHostContext.Provider>
      </div>
      {toast ? <div className="layer-window__toast">{toast}</div> : null}
    </div>
  );
};

export default LayerWindowApp;
