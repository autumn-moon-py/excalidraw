/**
 * 主窗口侧的图层窗口桥接。
 *
 * 独立图层窗口打开后：
 * - 把当前元素与 appState 子集推给它渲染；
 * - 接收它的图层命令，在持有 excalidrawAPI 的本窗口内执行（保证作用于最新场景）；
 * - 接收选择/折叠/命名等 appState 变更与定位请求。
 */
import { useExcalidrawElements } from "@excalidraw/excalidraw/components/App";
import { useUIAppState } from "@excalidraw/excalidraw/context/ui-appState";

import { useCallback, useEffect, useRef } from "react";

import type {
  AppState,
  ExcalidrawImperativeAPI,
} from "@excalidraw/excalidraw/types";

import {
  pickLayerPanelAppState,
  runLayerCommand,
} from "./components/LayerPanel/layerHost";

const PUBLISH_DELAY = 80;

export const LayerWindowBridge = ({
  excalidrawAPI,
}: {
  excalidrawAPI: ExcalidrawImperativeAPI | null;
}) => {
  const elements = useExcalidrawElements();
  const appState = useUIAppState();

  const apiRef = useRef(excalidrawAPI);
  apiRef.current = excalidrawAPI;
  const latestRef = useRef({ elements, appState });
  latestRef.current = { elements, appState };
  // 只有独立窗口存在时才需要推送快照
  const attachedRef = useRef(false);

  const pushState = useCallback(() => {
    const bridge = window.electronAPI;
    if (!bridge || !attachedRef.current) {
      return;
    }
    const latest = latestRef.current;
    bridge.pushLayerPanelState({
      elements: latest.elements,
      appState: pickLayerPanelAppState(latest.appState),
      title: document.title,
    });
  }, []);

  useEffect(() => {
    const bridge = window.electronAPI;
    if (!bridge) {
      return;
    }
    let cancelled = false;

    bridge.isLayerWindowDetached().then((value) => {
      if (cancelled) {
        return;
      }
      attachedRef.current = value;
      if (value) {
        pushState();
      }
    });

    const offOpened = bridge.onLayerWindowOpened(() => {
      attachedRef.current = true;
      pushState();
    });
    const offClosed = bridge.onLayerWindowClosed(() => {
      attachedRef.current = false;
    });
    const offStateRequest = bridge.onLayerPanelStateRequest(() => pushState());
    const offCommand = bridge.onLayerPanelCommand(({ requestId, command }) => {
      const target = apiRef.current;
      if (!target) {
        bridge.respondLayerPanelCommand(requestId, { error: "白板尚未就绪" });
        return;
      }
      try {
        bridge.respondLayerPanelCommand(requestId, {
          result: runLayerCommand(target, command),
        });
      } catch (error) {
        bridge.respondLayerPanelCommand(requestId, {
          error: (error as Error).message,
        });
      }
    });
    const offAppState = bridge.onLayerPanelAppState((patch) => {
      apiRef.current?.updateScene({
        appState: patch as AppState,
      });
    });
    const offScroll = bridge.onLayerPanelScrollTo((id) => {
      apiRef.current?.scrollToContent(id, {
        fitToContent: false,
        animate: true,
      });
    });

    return () => {
      cancelled = true;
      offOpened();
      offClosed();
      offStateRequest();
      offCommand();
      offAppState();
      offScroll();
    };
  }, [pushState]);

  // 场景或面板相关 appState 变化后，节流推送到独立窗口
  useEffect(() => {
    if (!attachedRef.current) {
      return;
    }
    const timer = window.setTimeout(pushState, PUBLISH_DELAY);
    return () => window.clearTimeout(timer);
  }, [
    elements,
    appState.selectedElementIds,
    appState.selectedGroupIds,
    appState.groupNames,
    appState.collapsedLayerGroups,
    appState.emptyLayerGroups,
    pushState,
  ]);

  return null;
};
