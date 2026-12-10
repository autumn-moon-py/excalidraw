import { sceneCoordsToViewportCoords } from "@excalidraw/common";

import { getElementAbsoluteCoords } from "@excalidraw/element";

import type {
  ElementsMap,
  ExcalidrawImageElement,
} from "@excalidraw/element/types";

import { updateTooltipPosition } from "./Tooltip";

import type { AppState } from "../types";

const TOOLTIP_CLASS = "excalidraw-image-layer-name";
const VISIBLE_CLASS = "excalidraw-image-layer-name--visible";

let visibleElementId: string | null = null;
let visibleName: string | null = null;

const getTooltipDiv = () => {
  let div = document.querySelector<HTMLDivElement>(`.${TOOLTIP_CLASS}`);
  if (!div) {
    div = document.createElement("div");
    div.classList.add(TOOLTIP_CLASS);
    document.body.appendChild(div);
  }
  return div;
};

/** 在图片元素上方悬浮显示其图层名 */
export const showImageLayerNameTooltip = (
  element: ExcalidrawImageElement,
  appState: AppState,
  elementsMap: ElementsMap,
) => {
  const name = element.layerName?.trim();
  if (!name) {
    hideImageLayerNameTooltip();
    return;
  }
  if (visibleElementId === element.id && visibleName === name) {
    return;
  }

  const tooltipDiv = getTooltipDiv();
  tooltipDiv.textContent = name;
  tooltipDiv.classList.add(VISIBLE_CLASS);

  const [x1, y1, x2] = getElementAbsoluteCoords(element, elementsMap);
  const topCenter = sceneCoordsToViewportCoords(
    { sceneX: (x1 + x2) / 2, sceneY: y1 },
    appState,
  );
  updateTooltipPosition(
    tooltipDiv,
    { left: topCenter.x, top: topCenter.y, width: 0, height: 0 },
    "top",
  );

  visibleElementId = element.id;
  visibleName = name;
};

export const hideImageLayerNameTooltip = () => {
  if (visibleElementId === null) {
    return;
  }
  visibleElementId = null;
  visibleName = null;
  document
    .querySelector<HTMLDivElement>(`.${TOOLTIP_CLASS}`)
    ?.classList.remove(VISIBLE_CLASS);
};
