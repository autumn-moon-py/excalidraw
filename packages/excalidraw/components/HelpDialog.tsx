import React from "react";

import { t } from "../i18n";
import { getShortcutKey } from "../shortcut";

import { Dialog } from "./Dialog";

import "./HelpDialog.scss";

import type { JSX } from "react";

type Entry = {
  label: string;
  /** 快捷键组合；为空时用 value 展示鼠标操作 */
  keys?: string[];
  value?: string;
};

type Group = {
  caption: string;
  entries: Entry[];
};

const key = (value: string) => getShortcutKey(value);

const INTRO_STEPS = [
  "从左侧工具栏选择工具（也可以按数字 1–0 或字母键），在画布上拖动即可绘制。",
  "双击图形或空白处直接输入文字；按 Esc 或 Ctrl+Enter 结束编辑，按 Enter 换行。",
  "选中元素后用方向键微调位置，按住 Shift 时每次移动 5 像素；拖动时按住 Alt 复制，按住 Shift 锁定比例或方向。",
  "用画框（F）划分页面，用编组（Ctrl+G）整理相关的元素。",
  "按 Ctrl+L 打开图层面板，拖动图层可调整层级，双击图层可重命名。",
  "记不住功能时，按 Ctrl+/ 打开命令面板，直接搜索功能名称。",
];

const CANVAS_MOUSE: Entry[] = [
  { label: "缩放画布", value: "滚轮" },
  { label: "精细缩放", value: "Shift + 滚轮（1%）" },
  { label: "快速缩放", value: "Ctrl + 滚轮（10%）" },
  { label: "平移画布", value: "按住右键拖动" },
  { label: "框选元素", value: "在空白处拖动" },
];

const ELEMENT_MOUSE: Entry[] = [
  { label: "添加或编辑文字", value: "双击图形或空白处" },
  { label: "编辑线条端点", value: "双击线条" },
  { label: "打开上下文菜单", value: "右键单击" },
  { label: "加选 / 减选", value: "Shift + 单击" },
  { label: "穿透分组选择", value: "Ctrl + 单击" },
  { label: "拖动复制", value: "Alt + 拖动" },
  { label: "等比缩放 / 锁定方向", value: "Shift + 拖动" },
];

const EDIT_ENTRIES: Entry[] = [
  { label: "撤销", keys: [key("CtrlOrCmd+Z")] },
  { label: "重做", keys: [key("CtrlOrCmd+Shift+Z"), "Ctrl+Y"] },
  { label: "剪切", keys: [key("CtrlOrCmd+X")] },
  { label: "复制", keys: [key("CtrlOrCmd+C")] },
  { label: "粘贴", keys: [key("CtrlOrCmd+V")] },
  { label: "全选", keys: [key("CtrlOrCmd+A")] },
  { label: "删除选中", keys: ["Delete", "Backspace"] },
  { label: "复制样式", keys: [key("CtrlOrCmd+Alt+C")] },
  { label: "粘贴样式", keys: [key("CtrlOrCmd+Alt+V")] },
  { label: "锁定 / 解锁", keys: [key("CtrlOrCmd+Shift+L")] },
];

const ARRANGE_ENTRIES: Entry[] = [
  { label: "编组", keys: [key("CtrlOrCmd+G")] },
  { label: "解组", keys: [key("CtrlOrCmd+Shift+G")] },
  { label: "上移一层", keys: [key("CtrlOrCmd+]")] },
  { label: "下移一层", keys: [key("CtrlOrCmd+[")] },
  { label: "置于顶层", keys: [key("CtrlOrCmd+Shift+]")] },
  { label: "置于底层", keys: [key("CtrlOrCmd+Shift+[")] },
  { label: "水平翻转", keys: [key("Shift+H")] },
  { label: "垂直翻转", keys: [key("Shift+V")] },
  { label: "对齐（上 / 下 / 左 / 右）", keys: [key("CtrlOrCmd+Shift+方向键")] },
  { label: "微调位置", value: "方向键（Shift 为 5 像素）" },
];

const LAYER_NAV_ENTRIES: Entry[] = [
  { label: "打开 / 关闭图层面板", keys: [key("CtrlOrCmd+L")] },
  { label: "选择上一个图层", keys: ["↑"] },
  { label: "选择下一个图层", keys: ["↓"] },
  { label: "连续多选", keys: ["Shift+↑", "Shift+↓"] },
  { label: "折叠 / 展开", keys: ["←", "→"] },
  { label: "递归折叠 / 展开", value: "Alt + 点击箭头" },
  { label: "清除搜索", keys: ["Esc"] },
];

const LAYER_ACTION_ENTRIES: Entry[] = [
  { label: "显示 / 隐藏图层", keys: ["Space"] },
  { label: "只显示此层", value: "Alt + 点击眼睛" },
  { label: "重命名", keys: ["F2", "Enter"] },
  { label: "复制图层", keys: [key("CtrlOrCmd+J")] },
  { label: "删除图层", keys: ["Delete"] },
  { label: "调整层级 / 移入组", value: "拖动图层行" },
  { label: "移出分组", value: "拖到列表底部空白处" },
  { label: "分离为独立窗口", value: "面板顶部「独立窗口」" },
];

const VIEW_ENTRIES: Entry[] = [
  { label: "适应全部内容", keys: [key("Shift+1")] },
  { label: "缩放到选区", keys: [key("Shift+2")] },
  { label: "放大到选区", keys: [key("Shift+3")] },
  { label: "放大", keys: [key("CtrlOrCmd++")] },
  { label: "缩小", keys: [key("CtrlOrCmd+-")] },
  { label: "重置缩放", keys: [key("CtrlOrCmd+0")] },
  { label: "显示 / 隐藏网格", keys: [key("CtrlOrCmd+'")] },
  { label: "对象吸附", keys: [key("Alt+S")] },
  { label: "命令面板", keys: [key("CtrlOrCmd+/"), key("CtrlOrCmd+Shift+P")] },
  { label: "打开帮助", keys: [key("Shift+?")] },
];

const FILE_ENTRIES: Entry[] = [
  { label: "打开文件", keys: [key("CtrlOrCmd+O")] },
  { label: "保存", keys: [key("CtrlOrCmd+S")] },
  { label: "导出图片", keys: [key("CtrlOrCmd+Shift+E")] },
  { label: "查找文字", keys: [key("CtrlOrCmd+F")] },
  { label: "清除画布", keys: [key("CtrlOrCmd+Delete")] },
  { label: "复制为 PNG", keys: [key("Shift+Alt+C")] },
];

const GROUPS: Group[] = [
  { caption: "画布导航", entries: CANVAS_MOUSE },
  { caption: "元素操作", entries: ELEMENT_MOUSE },
  { caption: "通用编辑", entries: EDIT_ENTRIES },
  { caption: "排列与层级", entries: ARRANGE_ENTRIES },
  { caption: "图层 · 选择与导航", entries: LAYER_NAV_ENTRIES },
  { caption: "图层 · 显示与编辑", entries: LAYER_ACTION_ENTRIES },
  { caption: "视图", entries: VIEW_ENTRIES },
  { caption: "文件与导出", entries: FILE_ENTRIES },
];

function* intersperse(as: JSX.Element[][], delim: string | null) {
  let first = true;
  for (const x of as) {
    if (!first) {
      yield delim;
    }
    first = false;
    yield x;
  }
}

const upperCaseSingleChars = (str: string) => {
  return str.replace(/\b[a-z]\b/, (c) => c.toUpperCase());
};

const ShortcutKey = (props: { children: React.ReactNode }) => (
  <kbd className="HelpDialog__key" {...props} />
);

const Shortcut = ({
  label,
  shortcuts,
  isOr = true,
}: {
  label: string;
  shortcuts: string[];
  isOr?: boolean;
}) => {
  const splitShortcutKeys = shortcuts.map((shortcut) => {
    const keys = shortcut.endsWith("++")
      ? [...shortcut.slice(0, -2).split("+"), "+"]
      : shortcut.split("+");

    return keys.map((shortcutKey) => (
      <ShortcutKey key={shortcutKey}>
        {upperCaseSingleChars(shortcutKey)}
      </ShortcutKey>
    ));
  });

  return (
    <div className="HelpDialog__shortcut">
      <div>{label}</div>
      <div className="HelpDialog__key-container">
        {[...intersperse(splitShortcutKeys, isOr ? t("helpDialog.or") : null)]}
      </div>
    </div>
  );
};

const EntryRow = (props: Entry) => {
  if (!props.keys?.length) {
    return (
      <div className="HelpDialog__shortcut">
        <div>{props.label}</div>
        <span className="HelpDialog__value">{props.value}</span>
      </div>
    );
  }
  return <Shortcut label={props.label} shortcuts={props.keys} />;
};

const ShortcutIsland = (props: Group) => (
  <div className="HelpDialog__island">
    <h4 className="HelpDialog__island-title">{props.caption}</h4>
    <div className="HelpDialog__island-content">
      {props.entries.map((entry) => (
        <EntryRow key={entry.label} {...entry} />
      ))}
    </div>
  </div>
);

const Intro = () => (
  <div className="HelpDialog__intro">
    <h3 className="HelpDialog__section-title">三分钟上手</h3>
    <ol className="HelpDialog__steps">
      {INTRO_STEPS.map((step, index) => (
        <li className="HelpDialog__step" key={step}>
          <span className="HelpDialog__step-index">{index + 1}</span>
          <span>{step}</span>
        </li>
      ))}
    </ol>
  </div>
);

export const HelpDialog = ({ onClose }: { onClose?: () => void }) => {
  const handleClose = React.useCallback(() => {
    if (onClose) {
      onClose();
    }
  }, [onClose]);

  return (
    <>
      <Dialog
        onCloseRequest={handleClose}
        title={t("helpDialog.title")}
        className={"HelpDialog"}
        size="wide"
      >
        <div className="HelpDialog__body" tabIndex={0}>
          <Intro />
          <div className="HelpDialog__masonry">
            {GROUPS.map((group) => (
              <ShortcutIsland key={group.caption} {...group} />
            ))}
          </div>
        </div>
      </Dialog>
    </>
  );
};
