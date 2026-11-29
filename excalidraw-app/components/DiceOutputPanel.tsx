import { useEffect, useRef, useState } from "react";

import { CloseIcon } from "@excalidraw/excalidraw/components/icons";

import "./DiceOutputPanel.scss";

import type { DesktopDiceOutputMessage } from "../global";

/** ARGB32 -> CSS 颜色，忽略透明度（与 gm_hub 的展示样式保持一致） */
const toCssColor = (argb: number) =>
  `#${(argb & 0xffffff).toString(16).padStart(6, "0")}`;

/**
 * 右下角骰子输出展示区。
 *
 * 消息由 gm_hub 通过本地桥接推送；右上角按钮与 gm_hub 的清空按钮等价，
 * 会清空主进程缓存并广播，所有窗口同步消失。
 */
const DiceOutputPanel = () => {
  const [messages, setMessages] = useState<DesktopDiceOutputMessage[]>([]);
  const listRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const unsubscribe = window.electronAPI?.onDiceOutput((next) =>
      setMessages(next),
    );
    return unsubscribe;
  }, []);

  useEffect(() => {
    const list = listRef.current;
    if (list) {
      list.scrollTop = list.scrollHeight;
    }
  }, [messages]);

  if (!messages.length) {
    return null;
  }

  const clearMessages = () => {
    // 先本地清空保证即时反馈，主进程随后广播空数组
    setMessages([]);
    void window.electronAPI?.clearDiceOutput();
  };

  return (
    <div className="dice-output-panel" data-testid="dice-output-panel">
      <button
        type="button"
        className="dice-output-panel__clear"
        title="清空骰子输出"
        aria-label="清空骰子输出"
        onClick={clearMessages}
      >
        {CloseIcon}
      </button>
      <div className="dice-output-panel__list" ref={listRef}>
        {messages.map((message, index) => (
          <div
            className="dice-output-panel__item"
            key={`${message.id}-${index}`}
            style={{ color: toCssColor(message.colorValue) }}
          >
            {message.text}
          </div>
        ))}
      </div>
    </div>
  );
};

export default DiceOutputPanel;
