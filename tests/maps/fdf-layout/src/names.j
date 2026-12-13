library FdfNames
    globals
        string array DefName
        boolean array DefSimple
        constant integer DEFS = 84
    endglobals
    function FdfNames0 takes nothing returns nothing
        set DefName[0] = "AllianceDialog"
        set DefName[1] = "AllianceSlot"
        set DefName[2] = "ChatDialog"
        set DefName[3] = "CinematicPanel"
        set DefName[4] = "ConsoleUI"
        set DefSimple[4] = true
        set DefName[5] = "EscMenuMainPanelDialogTextTemplate"
        set DefName[6] = "EscMenuMainPanel"
        set DefName[7] = "EscMenuBackdrop"
        set DefName[8] = "EscMenuOptionsPanel"
        set DefName[9] = "EscMenuSaveDialogTextTemplate"
        set DefName[10] = "EscMenuSaveGamePanel"
        set DefName[11] = "EscMenuButtonBackdropTemplate"
        set DefName[12] = "EscMenuButtonPushedBackdropTemplate"
        set DefName[13] = "EscMenuButtonDisabledBackdropTemplate"
        set DefName[14] = "EscMenuButtonDisabledPushedBackdropTemplate"
        set DefName[15] = "EscMenuControlBackdropTemplate"
        set DefName[16] = "EscMenuButtonMouseOverHighlightTemplate"
        set DefName[17] = "EscMenuButtonTemplate"
        set DefName[18] = "EscMenuButtonTextTemplate"
        set DefName[19] = "EscMenuInfoTextTemplate"
        set DefName[20] = "EscMenuTitleTextTemplate"
        set DefName[21] = "EscMenuLabelTextTemplate"
        set DefName[22] = "EscMenuSliderTemplate"
        set DefName[23] = "EscMenuScrollBarTemplate"
        set DefName[24] = "EscMenuPopupMenuMenuTemplate"
        set DefName[25] = "EscMenuPopupMenuTitleTemplate"
        set DefName[26] = "EscMenuPopupMenuArrowTemplate"
        set DefName[27] = "EscMenuPopupMenuTemplate"
        set DefName[28] = "EscMenuCheckBoxTemplate"
        set DefName[29] = "EscMenuRadioButtonTemplate"
        set DefName[30] = "EscMenuEditBoxTextTemplate"
        set DefName[31] = "EscMenuEditBoxBackdropTemplate"
        set DefName[32] = "EscMenuEditBoxTemplate"
        set DefName[33] = "EscMenuTextAreaTemplate"
        set DefName[34] = "GameResultDialog"
        set DefName[35] = "GameSaveSplashDialog"
        set DefName[36] = "InfoPanelBuildingDetail"
        set DefName[37] = "InfoPanelItemDetail"
        set DefName[38] = "InfoPanelTitleTextTemplate"
        set DefName[39] = "InfoPanelDescriptionTextTemplate"
        set DefName[40] = "InfoPanelLabelTextTemplate"
        set DefName[41] = "InfoPanelAttributeTextTemplate"
        set DefName[42] = "InfoPanelUnitDetail"
        set DefName[43] = "Leaderboard"
        set DefName[44] = "LogDialog"
        set DefName[45] = "Multiboard"
        set DefName[46] = "QuestButtonBaseTemplate"
        set DefName[47] = "QuestButtonBackdropTemplate"
        set DefName[48] = "QuestButtonPushedBackdropTemplate"
        set DefName[49] = "QuestButtonDisabledBackdropTemplate"
    endfunction
    function FdfNames1 takes nothing returns nothing
        set DefName[50] = "QuestButtonDisabledPushedBackdropTemplate"
        set DefName[51] = "QuestButtonMouseOverHighlightTemplate"
        set DefName[52] = "QuestButtonTemplate"
        set DefName[53] = "QuestCheckBox"
        set DefName[54] = "QuestListItem"
        set DefName[55] = "QuestItemListItem"
        set DefName[56] = "QuestCheckBox2"
        set DefName[57] = "QuestCheckBox3"
        set DefName[58] = "QuestMainListScrollBar"
        set DefName[59] = "QuestOptionalListScrollBar"
        set DefName[60] = "QuestItemListScrollBar"
        set DefName[61] = "QuestConditionListScrollBar"
        set DefName[62] = "SimpleReplayPanel"
        set DefSimple[62] = true
        set DefName[63] = "ResourceBarFrame"
        set DefSimple[63] = true
        set DefName[64] = "ScriptDialog"
        set DefName[65] = "ScriptDialogButton"
        set DefName[66] = "SimpleInfoPanelUnitDetail"
        set DefSimple[66] = true
        set DefName[67] = "SimpleInfoPanelCargoDetail"
        set DefSimple[67] = true
        set DefName[68] = "SimpleInfoPanelBuildingDetail"
        set DefSimple[68] = true
        set DefName[69] = "SimpleInfoPanelItemDetail"
        set DefSimple[69] = true
        set DefName[70] = "SimpleInfoPanelDestructableDetail"
        set DefSimple[70] = true
        set DefName[71] = "SimpleInfoPanelIconDamage"
        set DefSimple[71] = true
        set DefName[72] = "SimpleInfoPanelIconArmor"
        set DefSimple[72] = true
        set DefName[73] = "SimpleInfoPanelIconRank"
        set DefSimple[73] = true
        set DefName[74] = "SimpleInfoPanelIconFood"
        set DefSimple[74] = true
        set DefName[75] = "SimpleInfoPanelIconGold"
        set DefSimple[75] = true
        set DefName[76] = "SimpleInfoPanelIconHero"
        set DefSimple[76] = true
        set DefName[77] = "SimpleInfoPanelIconAlly"
        set DefSimple[77] = true
        set DefName[78] = "SuspendDialog"
        set DefName[79] = "SuspendPlayerSlot"
        set DefName[80] = "TimerDialog"
        set DefName[81] = "UnresponsiveDialog"
        set DefName[82] = "UpperButtonBarButtonTemplate"
        set DefSimple[82] = true
        set DefName[83] = "UpperButtonBarFrame"
        set DefSimple[83] = true
    endfunction
    function FdfNames takes nothing returns nothing
        call FdfNames0()
        call FdfNames1()
    endfunction
endlibrary
