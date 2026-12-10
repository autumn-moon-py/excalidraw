import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import ExcalidrawApp from "./App";
import LayerWindowApp from "./LayerWindowApp";

const rootElement = document.getElementById("root")!;
const root = createRoot(rootElement);

// Electron 独立图层窗口用 ?layerWindow=1 打开，只渲染图层面板，不加载画布
const isLayerWindow =
  new URLSearchParams(window.location.search).get("layerWindow") === "1";

root.render(
  <StrictMode>
    {isLayerWindow ? <LayerWindowApp /> : <ExcalidrawApp />}
  </StrictMode>,
);
