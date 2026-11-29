import { getShortcutFromShortcutName } from "@excalidraw/excalidraw/actions/shortcuts";
import DropdownMenuItem from "@excalidraw/excalidraw/components/dropdownMenu/DropdownMenuItem";
import { LoadIcon, save } from "@excalidraw/excalidraw/components/icons";
import { useI18n } from "@excalidraw/excalidraw/i18n";
import { MainMenu } from "@excalidraw/excalidraw/index";
import React from "react";

import {
  isDesktopApp,
  openFileFromDisk,
  saveToCurrentFile,
} from "../native-file";

export const AppMainMenu: React.FC = React.memo(() => {
  const { t } = useI18n();

  return (
    <MainMenu>
      {isDesktopApp() ? (
        <>
          <DropdownMenuItem
            icon={LoadIcon}
            onSelect={() => openFileFromDisk()}
            data-testid="load-button"
            shortcut={getShortcutFromShortcutName("loadScene")}
          >
            {t("buttons.load")}
          </DropdownMenuItem>
          <DropdownMenuItem
            icon={save}
            onSelect={() => saveToCurrentFile()}
            data-testid="save-button"
            shortcut={getShortcutFromShortcutName("saveScene")}
          >
            {t("buttons.save")}
          </DropdownMenuItem>
        </>
      ) : (
        <>
          <MainMenu.DefaultItems.LoadScene />
          <MainMenu.DefaultItems.SaveToActiveFile />
        </>
      )}
      <MainMenu.DefaultItems.Export />
      <MainMenu.DefaultItems.SaveAsImage />
      <MainMenu.DefaultItems.Help />
      <MainMenu.DefaultItems.ClearCanvas />
    </MainMenu>
  );
});
