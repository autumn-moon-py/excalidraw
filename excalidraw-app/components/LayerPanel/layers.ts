/**
 * 图层面板：把场景元素组织成"元素 / 分组 / 画框"的树，并提供显隐、锁定、
 * 改名、删除、层级排序等操作。
 *
 * 说明：
 * - 面板从上到下 = 画布从最上层到最下层。
 * - 形状内的绑定文字不单独成行，跟随其形状。
 * - 隐藏/锁定作用到整行（分组、画框包含全部后代）。
 */
import { arrayToMap, randomId } from "@excalidraw/common";

import { CaptureUpdateAction } from "@excalidraw/excalidraw";

import {
  addToGroup,
  duplicateElements,
  getBoundTextElementId,
  newElementWith,
  syncInvalidIndices,
  syncMovedIndices,
} from "@excalidraw/element";

import type { ExcalidrawElement } from "@excalidraw/element/types";
import type { ExcalidrawImperativeAPI } from "@excalidraw/excalidraw/types";

/** 面板操作只需要这两个方法，接受 imperative API 或 App 实例 */
export type LayerApp = Pick<
  ExcalidrawImperativeAPI,
  "updateScene" | "getSceneElementsIncludingDeleted"
>;

export type LayerNodeKind = "element" | "group" | "frame";

export type LayerNode = {
  id: string;
  kind: LayerNodeKind;
  name: string;
  /** 全部后代都隐藏时为 true */
  hidden: boolean;
  /** 只有部分后代隐藏时为 true */
  partiallyHidden: boolean;
  /** 全部后代都锁定时为 true */
  locked: boolean;
  /** 只有部分后代锁定时为 true */
  partiallyLocked: boolean;
  /** 本行控制的全部元素 id（分组/画框为全部后代） */
  elementIds: string[];
  /** 排序用：后代元素在场景数组中的最大下标（越大越靠上） */
  zKey: number;
  children: LayerNode[];
  parentId: string | null;
};

const TYPE_LABELS: Record<string, string> = {
  rectangle: "矩形",
  diamond: "菱形",
  ellipse: "椭圆",
  arrow: "箭头",
  line: "线条",
  freedraw: "自由绘制",
  text: "文本",
  image: "图片",
  frame: "画框",
  magicframe: "魔框",
  embeddable: "嵌入",
  iframe: "网页",
};

export const isFrameElement = (element: ExcalidrawElement) =>
  element.type === "frame" || element.type === "magicframe";

/** 面板中单独成行的元素（排除绑定文字） */
export const isListedElement = (element: ExcalidrawElement) =>
  !element.isDeleted && !(element.type === "text" && !!element.containerId);

export const getElementDisplayName = (element: ExcalidrawElement): string => {
  if (element.type === "frame" || element.type === "magicframe") {
    return element.name || "画框";
  }
  if (element.layerName) {
    return element.layerName;
  }
  if (element.type === "text") {
    const text = element.text.trim().replace(/\s+/g, " ");
    return text ? text.slice(0, 24) : "文本";
  }
  return TYPE_LABELS[element.type] ?? element.type;
};

/** 构建图层树；元素按场景数组顺序（自下而上）传入 */
export const buildLayerTree = (
  elements: readonly ExcalidrawElement[],
  groupNames: Record<string, string> = {},
  emptyLayerGroups: Record<string, boolean> = {},
): LayerNode[] => {
  const hiddenById = new Map(
    elements.map((element) => [element.id, !!element.hidden]),
  );
  const lockedById = new Map(
    elements.map((element) => [element.id, !!element.locked]),
  );

  const zOf = new Map<string, number>();
  elements.forEach((element, index) => zOf.set(element.id, index));

  const listed = elements.filter(isListedElement);
  const frameIds = new Set(
    listed.filter(isFrameElement).map((element) => element.id),
  );

  const nodes = new Map<string, LayerNode>();
  const childIds = new Map<string, string[]>();
  const pushChild = (parentId: string | null, childId: string) => {
    const key = parentId ?? "";
    const arr = childIds.get(key) ?? [];
    arr.push(childId);
    childIds.set(key, arr);
  };

  const ensureGroupNode = (groupId: string) => {
    if (!nodes.has(groupId)) {
      nodes.set(groupId, {
        id: groupId,
        kind: "group",
        name: "分组",
        hidden: false,
        partiallyHidden: false,
        locked: false,
        partiallyLocked: false,
        elementIds: [],
        zKey: -1,
        children: [],
        parentId: null,
      });
    }
  };

  // 画框节点（顶层）
  for (const element of listed) {
    if (!isFrameElement(element)) {
      continue;
    }
    nodes.set(element.id, {
      id: element.id,
      kind: "frame",
      name: getElementDisplayName(element),
      hidden: !!element.hidden,
      partiallyHidden: false,
      locked: !!element.locked,
      partiallyLocked: false,
      elementIds: [element.id],
      zKey: zOf.get(element.id) ?? -1,
      children: [],
      parentId: null,
    });
    pushChild(null, element.id);
  }

  // 元素节点
  for (const element of listed) {
    if (isFrameElement(element)) {
      continue;
    }
    nodes.set(element.id, {
      id: element.id,
      kind: "element",
      name: getElementDisplayName(element),
      hidden: !!element.hidden,
      partiallyHidden: false,
      locked: !!element.locked,
      partiallyLocked: false,
      elementIds: [element.id],
      zKey: zOf.get(element.id) ?? -1,
      children: [],
      parentId: null,
    });

    let parentId: string | null = null;
    if (element.groupIds.length) {
      parentId = element.groupIds[0];
      ensureGroupNode(parentId);
    } else if (element.frameId && frameIds.has(element.frameId)) {
      parentId = element.frameId;
    }
    nodes.get(element.id)!.parentId = parentId;
    pushChild(parentId, element.id);
  }

  // 分组节点的父容器：更外层的分组，否则取成员所在的画框
  for (const [id, node] of nodes) {
    if (node.kind !== "group") {
      continue;
    }
    let parentId: string | null = null;
    for (const element of listed) {
      const idx = element.groupIds.indexOf(id);
      if (idx === -1) {
        continue;
      }
      if (idx + 1 < element.groupIds.length) {
        parentId = element.groupIds[idx + 1];
        ensureGroupNode(parentId);
      } else if (element.frameId && frameIds.has(element.frameId)) {
        parentId = element.frameId;
      }
      break;
    }
    node.parentId = parentId;
    pushChild(parentId, id);
  }

  // 空分组：显式创建、还没有成员的分组，作为顶层节点占位显示
  for (const groupId of Object.keys(emptyLayerGroups)) {
    if (nodes.has(groupId)) {
      continue;
    }
    nodes.set(groupId, {
      id: groupId,
      kind: "group",
      name: groupNames[groupId] || "新建分组",
      hidden: false,
      partiallyHidden: false,
      locked: false,
      partiallyLocked: false,
      elementIds: [],
      // 排在最上层，创建后能立刻看到
      zKey: Number.MAX_SAFE_INTEGER,
      children: [],
      parentId: null,
    });
    pushChild(null, groupId);
  }

  // 自底向上汇总
  const build = (id: string): LayerNode => {
    const node = nodes.get(id)!;
    node.children = (childIds.get(id) ?? [])
      .map((childId) => nodes.get(childId)!)
      .sort((a, b) => b.zKey - a.zKey)
      .map((child) => build(child.id));

    const elementIds: string[] = [...node.elementIds];
    let zKey = node.zKey;
    for (const child of node.children) {
      elementIds.push(...child.elementIds);
      zKey = Math.max(zKey, child.zKey);
    }
    node.elementIds = elementIds;
    node.zKey = zKey;

    // 隐藏/锁定按后代元素统计，区分“全部 / 部分”
    const hiddenCount = elementIds.filter(
      (elementId) => hiddenById.get(elementId) === true,
    ).length;
    const lockedCount = elementIds.filter(
      (elementId) => lockedById.get(elementId) === true,
    ).length;
    node.hidden = elementIds.length > 0 && hiddenCount === elementIds.length;
    node.partiallyHidden = hiddenCount > 0 && hiddenCount < elementIds.length;
    node.locked = elementIds.length > 0 && lockedCount === elementIds.length;
    node.partiallyLocked = lockedCount > 0 && lockedCount < elementIds.length;

    if (node.children.length) {
      if (node.kind === "group") {
        const firstName = node.children[0]?.name ?? "";
        node.name =
          groupNames[node.id] || (firstName ? `${firstName} 组` : "分组");
      }
    }
    return node;
  };

  return (childIds.get("") ?? [])
    .map((id) => nodes.get(id)!)
    .sort((a, b) => {
      // 分组节点此时 zKey 仍为 -1，先用其成员的最大下标
      return maxZ(b) - maxZ(a);
    })
    .map((node) => build(node.id));

  function maxZ(node: LayerNode): number {
    if (node.kind !== "group") {
      return node.zKey;
    }
    let max = -1;
    for (const element of listed) {
      const idx = zOf.get(element.id) ?? -1;
      if (element.groupIds.includes(node.id)) {
        max = Math.max(max, idx);
      }
    }
    return max;
  }
};

/** 展开元素 id：绑定文字跟随其容器 */
export const withBoundTextElements = (
  elements: readonly ExcalidrawElement[],
  ids: Iterable<string>,
): Set<string> => {
  const result = new Set<string>(ids);
  for (const element of elements) {
    if (!result.has(element.id)) {
      continue;
    }
    const boundTextId = getBoundTextElementId(element);
    if (boundTextId) {
      result.add(boundTextId);
    }
  }
  return result;
};

const commitElements = (
  app: LayerApp,
  elements: readonly ExcalidrawElement[],
) => {
  app.updateScene({
    elements: syncInvalidIndices(elements),
    captureUpdate: CaptureUpdateAction.IMMEDIATELY,
  });
};

export const setElementsHidden = (
  app: LayerApp,
  elementIds: Iterable<string>,
  hidden: boolean,
) => {
  const all = app.getSceneElementsIncludingDeleted();
  const target = withBoundTextElements(all, elementIds);
  commitElements(
    app,
    all.map((element) =>
      target.has(element.id) && !!element.hidden !== hidden
        ? newElementWith(element, { hidden })
        : element,
    ),
  );
};

export const setElementsLocked = (
  app: LayerApp,
  elementIds: Iterable<string>,
  locked: boolean,
) => {
  const all = app.getSceneElementsIncludingDeleted();
  const target = withBoundTextElements(all, elementIds);
  commitElements(
    app,
    all.map((element) =>
      target.has(element.id) && element.locked !== locked
        ? newElementWith(element, { locked })
        : element,
    ),
  );
};

export const renameElement = (
  app: LayerApp,
  elementId: string,
  name: string,
) => {
  const all = app.getSceneElementsIncludingDeleted();
  const trimmed = name.trim();
  commitElements(
    app,
    all.map((element) => {
      if (element.id !== elementId) {
        return element;
      }
      if (element.type === "frame" || element.type === "magicframe") {
        return newElementWith(element, { name: trimmed || null });
      }
      return newElementWith(element, { layerName: trimmed });
    }),
  );
};

export const deleteElements = (app: LayerApp, elementIds: Iterable<string>) => {
  const all = app.getSceneElementsIncludingDeleted();
  const target = withBoundTextElements(all, elementIds);
  commitElements(
    app,
    all.map((element) =>
      target.has(element.id) && !element.isDeleted
        ? newElementWith(element, { isDeleted: true })
        : element,
    ),
  );
};

/**
 * 把一批元素移动到锚点元素的上方/下方（显示层语义）。
 * anchorId 为参照行所代表的元素；仅在同层之间使用。
 */
export const moveElements = (
  app: LayerApp,
  movingIds: Iterable<string>,
  anchorId: string,
  position: "above" | "below",
) => {
  const all = app.getSceneElementsIncludingDeleted();
  const movingSet = withBoundTextElements(all, movingIds);
  const moving = all.filter((element) => movingSet.has(element.id));
  if (!moving.length) {
    return;
  }
  const rest = all.filter((element) => !movingSet.has(element.id));
  const anchorIndex = rest.findIndex((element) => element.id === anchorId);
  if (anchorIndex === -1) {
    return;
  }
  // 显示层"上方" = 更高 z = 数组更靠后
  const insertAt = position === "above" ? anchorIndex + 1 : anchorIndex;
  commitElements(app, [
    ...rest.slice(0, insertAt),
    ...moving,
    ...rest.slice(insertAt),
  ]);
};

/** 整场景显隐（用于“全部显示/全部隐藏”） */
export const setAllElementsHidden = (app: LayerApp, hidden: boolean) => {
  const all = app.getSceneElementsIncludingDeleted();
  commitElements(
    app,
    all.map((element) =>
      !element.isDeleted && !!element.hidden !== hidden
        ? newElementWith(element, { hidden })
        : element,
    ),
  );
};

/** 只显示指定图层，其余全部隐藏（Alt+点眼睛的“单独显示”） */
export const setOtherElementsHidden = (
  app: LayerApp,
  elementIds: Iterable<string>,
) => {
  const all = app.getSceneElementsIncludingDeleted();
  const target = withBoundTextElements(all, elementIds);
  commitElements(
    app,
    all.map((element) => {
      if (element.isDeleted) {
        return element;
      }
      const shouldHide = !target.has(element.id);
      return !!element.hidden === shouldHide
        ? element
        : newElementWith(element, { hidden: shouldHide });
    }),
  );
};

/** 拖拽落点：目标分组链（最内层在前）、目标画框、排序锚点 */
export type LayerDropTarget = {
  groupChain: string[];
  frameId: string | null;
  /** 需要保留的分组 id（拖动的分组自身及其内部子组） */
  preserveGroupIds?: string[];
  /** null 表示整段移动到最底层 */
  anchor: { id: string; position: "above" | "below" } | null;
};

/**
 * 跨层级移动：同时处理“换组/换画框”和 z 序插入。
 * 只提交一次 updateScene，保证一次拖拽只产生一条撤销记录。
 */
export const moveElementsToLayer = (
  app: LayerApp,
  elementIds: Iterable<string>,
  target: LayerDropTarget,
) => {
  const all = app.getSceneElementsIncludingDeleted();
  const movingSet = withBoundTextElements(all, elementIds);
  const moving = all.filter((element) => movingSet.has(element.id));
  if (!moving.length) {
    return;
  }
  const rest = all.filter((element) => !movingSet.has(element.id));
  // 被一起拖动的画框，其内部元素保持原有归属
  const movingFrameIds = new Set(
    moving
      .filter((element) => isFrameElement(element))
      .map((element) => element.id),
  );
  const isFrameContent = (element: ExcalidrawElement) =>
    !!element.frameId && movingFrameIds.has(element.frameId);
  const preserveGroupIds = new Set(target.preserveGroupIds ?? []);
  const reparented = moving.map((element) =>
    isFrameContent(element)
      ? element
      : newElementWith(element, {
          // 拖动分组时保留它自己的分组结构，只替换外层归属
          groupIds: [
            ...element.groupIds.filter((id) => preserveGroupIds.has(id)),
            ...target.groupChain,
          ],
          frameId: target.frameId,
        }),
  );
  let insertAt = 0;
  if (target.anchor) {
    const anchorIndex = rest.findIndex(
      (element) => element.id === target.anchor!.id,
    );
    if (anchorIndex !== -1) {
      insertAt =
        target.anchor.position === "above" ? anchorIndex + 1 : anchorIndex;
    }
  }
  commitElements(app, [
    ...rest.slice(0, insertAt),
    ...reparented,
    ...rest.slice(insertAt),
  ]);
};

/**
 * 选中元素的共同祖先分组（最深的一层）。
 * 若全部落在同一分组内，新分组应建在该分组内部（子组），否则建在最外层。
 */
const getCommonAncestorGroupId = (
  elements: readonly ExcalidrawElement[],
): string | null => {
  if (!elements.length) {
    return null;
  }
  const chains = elements.map((element) => element.groupIds);
  const shortest = Math.min(...chains.map((chain) => chain.length));
  let depth = 0;
  outer: while (depth < shortest) {
    const expected = chains[0][chains[0].length - 1 - depth];
    for (const chain of chains) {
      if (chain[chain.length - 1 - depth] !== expected) {
        break outer;
      }
    }
    depth++;
  }
  return depth > 0 ? chains[0][chains[0].length - depth] : null;
};

/**
 * 把一批元素包进一个新分组，返回新分组 id。
 * 同组内选中时新分组作为该组的子组，否则建在最外层。
 */
export const groupLayerElements = (
  app: LayerApp,
  elementIds: Iterable<string>,
): string => {
  const all = app.getSceneElementsIncludingDeleted();
  const target = withBoundTextElements(all, elementIds);
  const members = all.filter((element) => target.has(element.id));
  const ancestorGroupId = getCommonAncestorGroupId(members);
  const groupId = randomId();
  commitElements(
    app,
    all.map((element) =>
      target.has(element.id)
        ? newElementWith(element, {
            groupIds: addToGroup(element.groupIds, groupId, ancestorGroupId),
          })
        : element,
    ),
  );
  return groupId;
};

/** 解散指定分组（元素保留更高层的分组归属） */
export const ungroupLayer = (app: LayerApp, groupId: string) => {
  const all = app.getSceneElementsIncludingDeleted();
  commitElements(
    app,
    all.map((element) =>
      element.groupIds.includes(groupId)
        ? newElementWith(element, {
            groupIds: element.groupIds.filter((id) => id !== groupId),
          })
        : element,
    ),
  );
};

/** 把一批元素从指定分组移出（只去掉这一层分组） */
export const removeElementsFromGroup = (
  app: LayerApp,
  elementIds: Iterable<string>,
  groupId: string,
) => {
  const all = app.getSceneElementsIncludingDeleted();
  const target = withBoundTextElements(all, elementIds);
  commitElements(
    app,
    all.map((element) =>
      target.has(element.id) && element.groupIds.includes(groupId)
        ? newElementWith(element, {
            groupIds: element.groupIds.filter((id) => id !== groupId),
          })
        : element,
    ),
  );
};

/** 把一批元素移入画框（保留原有分组） */
export const moveElementsToFrame = (
  app: LayerApp,
  elementIds: Iterable<string>,
  frameId: string,
) => {
  const all = app.getSceneElementsIncludingDeleted();
  const target = withBoundTextElements(all, elementIds);
  commitElements(
    app,
    all.map((element) =>
      target.has(element.id) && element.frameId !== frameId
        ? newElementWith(element, { frameId })
        : element,
    ),
  );
};

/** 复制一批元素（含绑定文字），返回新元素 id，便于选中副本 */
export const duplicateLayerElements = (
  app: LayerApp,
  elementIds: Iterable<string>,
): string[] => {
  const all = app.getSceneElementsIncludingDeleted();
  const target = withBoundTextElements(all, elementIds);
  const idsOfElementsToDuplicate = new Map(
    all
      .filter((element) => target.has(element.id) && !element.isDeleted)
      .map((element) => [element.id, element] as const),
  );
  if (!idsOfElementsToDuplicate.size) {
    return [];
  }
  const { elementsWithDuplicates, duplicatedElements } = duplicateElements({
    type: "in-place",
    elements: all,
    idsOfElementsToDuplicate,
    appState: { editingGroupId: null, selectedGroupIds: {} },
    randomizeSeed: true,
    overrides: ({ origElement, origIdToDuplicateId }) => {
      const duplicateFrameId = origElement.frameId
        ? origIdToDuplicateId.get(origElement.frameId)
        : null;
      return {
        x: origElement.x + 10,
        y: origElement.y + 10,
        frameId: duplicateFrameId ?? origElement.frameId,
      };
    },
  });
  commitElements(
    app,
    syncMovedIndices(elementsWithDuplicates, arrayToMap(duplicatedElements)),
  );
  return duplicatedElements.map((element) => element.id);
};
