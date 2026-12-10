/**
 * 图层面板的宿主张力层。
 *
 * 面板既可能内嵌在白板窗口（直接持有 excalidrawAPI），也可能运行在独立的
 * Electron 窗口（只有镜像状态，操作通过 IPC 回到白板窗口执行）。这里用统一的
 * 接口 + 命令协议把两种形态隔离开，面板组件本身不感知运行位置。
 */
import React, { useContext } from "react";

import type { ExcalidrawElement } from "@excalidraw/element/types";
import type { UIAppState } from "@excalidraw/excalidraw/types";

import {
  deleteElements,
  duplicateLayerElements,
  groupLayerElements,
  moveElements,
  moveElementsToFrame,
  moveElementsToLayer,
  removeElementsFromGroup,
  renameElement,
  setAllElementsHidden,
  setElementsHidden,
  setElementsLocked,
  setOtherElementsHidden,
  ungroupLayer,
} from "./layers";

import type { LayerApp, LayerDropTarget } from "./layers";

/** 图层面板依赖的 appState 子集 */
export type LayerPanelAppState = Pick<
  UIAppState,
  | "selectedElementIds"
  | "selectedGroupIds"
  | "groupNames"
  | "collapsedLayerGroups"
  | "emptyLayerGroups"
>;

/** 主窗口推送给独立窗口的快照 */
export type LayerPanelSnapshot = {
  elements: readonly ExcalidrawElement[];
  appState: LayerPanelAppState;
  title: string;
};

export const pickLayerPanelAppState = (
  appState: UIAppState,
): LayerPanelAppState => ({
  selectedElementIds: appState.selectedElementIds,
  selectedGroupIds: appState.selectedGroupIds,
  groupNames: appState.groupNames,
  collapsedLayerGroups: appState.collapsedLayerGroups,
  emptyLayerGroups: appState.emptyLayerGroups,
});

export const EMPTY_LAYER_APP_STATE: LayerPanelAppState = {
  selectedElementIds: {},
  selectedGroupIds: {},
  groupNames: {},
  collapsedLayerGroups: {},
  emptyLayerGroups: {},
};

/**
 * 面板可发出的全部图层操作。用可序列化的命令描述，独立窗口把它转回主窗口执行，
 * 保证操作总是基于白板窗口里的最新元素，而不是镜像快照。
 */
export type LayerCommand =
  | { type: "set-hidden"; ids: string[]; hidden: boolean }
  | { type: "set-locked"; ids: string[]; locked: boolean }
  | { type: "set-all-hidden"; hidden: boolean }
  | { type: "solo-hidden"; ids: string[] }
  | { type: "rename"; id: string; name: string }
  | { type: "delete"; ids: string[] }
  | {
      type: "move";
      ids: string[];
      anchorId: string;
      position: "above" | "below";
    }
  | { type: "move-to-layer"; ids: string[]; target: LayerDropTarget }
  | { type: "group"; ids: string[] }
  | { type: "ungroup"; groupId: string }
  | { type: "remove-from-group"; ids: string[]; groupId: string }
  | { type: "move-to-frame"; ids: string[]; frameId: string }
  | { type: "duplicate"; ids: string[] };

export type LayerCommandResult = {
  /** 复制产生的新元素 id */
  newIds?: string[];
  /** 编组产生的分组 id */
  groupId?: string;
};

/** 在持有 excalidrawAPI 的窗口里同步执行命令 */
export const runLayerCommand = (
  app: LayerApp,
  command: LayerCommand,
): LayerCommandResult => {
  switch (command.type) {
    case "set-hidden":
      setElementsHidden(app, command.ids, command.hidden);
      return {};
    case "set-locked":
      setElementsLocked(app, command.ids, command.locked);
      return {};
    case "set-all-hidden":
      setAllElementsHidden(app, command.hidden);
      return {};
    case "solo-hidden":
      setOtherElementsHidden(app, command.ids);
      return {};
    case "rename":
      renameElement(app, command.id, command.name);
      return {};
    case "delete":
      deleteElements(app, command.ids);
      return {};
    case "move":
      moveElements(app, command.ids, command.anchorId, command.position);
      return {};
    case "move-to-layer":
      moveElementsToLayer(app, command.ids, command.target);
      return {};
    case "group":
      return { groupId: groupLayerElements(app, command.ids) };
    case "ungroup":
      ungroupLayer(app, command.groupId);
      return {};
    case "remove-from-group":
      removeElementsFromGroup(app, command.ids, command.groupId);
      return {};
    case "move-to-frame":
      moveElementsToFrame(app, command.ids, command.frameId);
      return {};
    case "duplicate":
      return { newIds: duplicateLayerElements(app, command.ids) };
  }
};

/** 面板使用方注入的数据与操作能力 */
export type LayerPanelHost = {
  elements: readonly ExcalidrawElement[];
  appState: LayerPanelAppState;
  setAppState: (
    patch:
      | Partial<LayerPanelAppState>
      | ((prev: LayerPanelAppState) => Partial<LayerPanelAppState>),
  ) => void;
  toast: (message: string) => void;
  scrollToContent: (elementId: string) => void;
  command: (command: LayerCommand) => Promise<LayerCommandResult>;
};

export const LayerPanelHostContext = React.createContext<LayerPanelHost | null>(
  null,
);

export const useLayerPanelHost = (): LayerPanelHost => {
  const host = useContext(LayerPanelHostContext);
  if (!host) {
    throw new Error("LayerPanel 必须在 LayerPanelHostContext 内使用");
  }
  return host;
};
