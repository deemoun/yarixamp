import YarixAmpCore
import Foundation
import CoreGraphics

public struct SpriteSlice {
    public let name: String
    public let sheet: String
    public let rect: CGRect
    
    public init(_ name: String, _ sheet: String, _ x: CGFloat, _ y: CGFloat, _ w: CGFloat, _ h: CGFloat) {
        self.name = name
        self.sheet = sheet
        self.rect = CGRect(x: x, y: y, width: w, height: h)
    }
}

public enum SpriteCatalog {
    private static let slices: [String: SpriteSlice] = {
        struct Entry: Decodable {
            let name, sheet: String
            let x, y, width, height: CGFloat
        }
        guard let data = yarixamp_sprites().copiedData(),
              let entries = try? JSONDecoder().decode([Entry].self, from: data) else {
            preconditionFailure("Invalid built-in sprite catalog")
        }
        return Dictionary(uniqueKeysWithValues: entries.map {
            ($0.sheet + "." + $0.name, SpriteSlice($0.name, $0.sheet, $0.x, $0.y, $0.width, $0.height))
        })
    }()

    private static func lookup(_ key: String) -> SpriteSlice {
        guard let slice = slices[key] else { preconditionFailure("Unknown built-in sprite " + key) }
        return slice
    }

    
    // MARK: - MAIN.BMP
    public static let mainWindowBackground = lookup("MAIN.MAIN_BG")
    
    // MARK: - CBUTTONS.BMP (Transport buttons)
    public static let prevNormal = lookup("CBUTTONS.PREV")
    public static let prevPressed = lookup("CBUTTONS.PREV_P")
    
    public static let playNormal = lookup("CBUTTONS.PLAY")
    public static let playPressed = lookup("CBUTTONS.PLAY_P")
    
    public static let pauseNormal = lookup("CBUTTONS.PAUSE")
    public static let pausePressed = lookup("CBUTTONS.PAUSE_P")
    
    public static let stopNormal = lookup("CBUTTONS.STOP")
    public static let stopPressed = lookup("CBUTTONS.STOP_P")
    
    public static let nextNormal = lookup("CBUTTONS.NEXT")
    public static let nextPressed = lookup("CBUTTONS.NEXT_P")
    
    public static let ejectNormal = lookup("CBUTTONS.EJECT")
    public static let ejectPressed = lookup("CBUTTONS.EJECT_P")
    
    // MARK: - TITLEBAR.BMP
    public static let titleBarNormal = lookup("TITLEBAR.TITLEBAR")
    public static let titleBarSelected = lookup("TITLEBAR.TITLEBAR_SEL")
    
    public static let optionsNormal = lookup("TITLEBAR.OPTIONS")
    public static let optionsPressed = lookup("TITLEBAR.OPTIONS_P")
    
    public static let minimizeNormal = lookup("TITLEBAR.MINIMIZE")
    public static let minimizePressed = lookup("TITLEBAR.MINIMIZE_P")
    
    public static let shadeNormal = lookup("TITLEBAR.SHADE")
    public static let shadePressed = lookup("TITLEBAR.SHADE_P")
    
    public static let closeNormal = lookup("TITLEBAR.CLOSE")
    public static let closePressed = lookup("TITLEBAR.CLOSE_P")
    
    // ClutterBar (O, A, I, D, V)
    public static let clutterBarBg = lookup("TITLEBAR.CLUTTER_BG")
    /// The empty strip shown when "Always show Clutterbar" is off and the mouse isn't over it
    public static let clutterBarHidden = lookup("TITLEBAR.CLUTTER_BG_HIDDEN")
    public static let clutterOActive = lookup("TITLEBAR.CLUTTER_O")
    public static let clutterAActive = lookup("TITLEBAR.CLUTTER_A")
    public static let clutterIActive = lookup("TITLEBAR.CLUTTER_I")
    public static let clutterDActive = lookup("TITLEBAR.CLUTTER_D")
    public static let clutterVActive = lookup("TITLEBAR.CLUTTER_V")
    
    // Shade mode sprites
    public static let mainShadeBg = lookup("TITLEBAR.MAIN_SHADE_BG")
    public static let mainShadeBgSelected = lookup("TITLEBAR.MAIN_SHADE_BG_SEL")
    public static let mainShadeButtonSelected = lookup("TITLEBAR.MAIN_SHADE_BTN_SEL")
    public static let mainShadeButtonSelectedDepressed = lookup("TITLEBAR.MAIN_SHADE_BTN_SEL_P")
    public static let mainShadePosBg = lookup("TITLEBAR.MAIN_SHADE_POS_BG")
    public static let mainShadePosThumb = lookup("TITLEBAR.MAIN_SHADE_POS_THUMB")
    public static let mainShadePosThumbLeft = lookup("TITLEBAR.MAIN_SHADE_POS_THUMB_L")
    public static let mainShadePosThumbRight = lookup("TITLEBAR.MAIN_SHADE_POS_THUMB_R")
    
    // MARK: - VOLUME.BMP (68 x 420, 28 vertical frames of 68x13 with 15px pitch, thumb at y=422)
    public static func volumeBg(frame: Int) -> SpriteSlice {
        let clamped = max(0, min(27, frame))
        return lookup("VOLUME.VOL_BG_\(clamped)")
    }
    public static let volumeThumb = lookup("VOLUME.VOL_THUMB")
    public static let volumeThumbPressed = lookup("VOLUME.VOL_THUMB_P")
    
    // MARK: - BALANCE.BMP (38 x 420, 28 vertical frames of 38x13 with 15px pitch, thumb at y=422)
    public static func balanceBg(frame: Int) -> SpriteSlice {
        let clamped = max(0, min(27, frame))
        return lookup("BALANCE.BAL_BG_\(clamped)")
    }
    public static let balanceThumb = lookup("BALANCE.BAL_THUMB")
    public static let balanceThumbPressed = lookup("BALANCE.BAL_THUMB_P")
    
    // MARK: - POSBAR.BMP (Position seek bar)
    public static let posBarBg = lookup("POSBAR.POS_BG")
    public static let posBarThumb = lookup("POSBAR.POS_THUMB")
    public static let posBarThumbPressed = lookup("POSBAR.POS_THUMB_P")
    
    // MARK: - SHUFREP.BMP (Shuffle, Repeat, EQ, Playlist toggles)
    public static let shuffleOff = lookup("SHUFREP.SHUF_OFF")
    public static let shuffleOffPressed = lookup("SHUFREP.SHUF_OFF_P")
    public static let shuffleOn = lookup("SHUFREP.SHUF_ON")
    public static let shuffleOnPressed = lookup("SHUFREP.SHUF_ON_P")
    
    public static let repeatOff = lookup("SHUFREP.REP_OFF")
    public static let repeatOffPressed = lookup("SHUFREP.REP_OFF_P")
    public static let repeatOn = lookup("SHUFREP.REP_ON")
    public static let repeatOnPressed = lookup("SHUFREP.REP_ON_P")
    
    public static let eqToggleOff = lookup("SHUFREP.EQ_OFF")
    public static let eqToggleOn = lookup("SHUFREP.EQ_ON")
    public static let eqToggleOffPressed = lookup("SHUFREP.EQ_OFF_P")
    public static let eqToggleOnPressed = lookup("SHUFREP.EQ_ON_P")
    
    public static let plToggleOff = lookup("SHUFREP.PL_OFF")
    public static let plToggleOn = lookup("SHUFREP.PL_ON")
    public static let plToggleOffPressed = lookup("SHUFREP.PL_OFF_P")
    public static let plToggleOnPressed = lookup("SHUFREP.PL_ON_P")
    
    // MARK: - MONOSTER.BMP
    public static let stereoOff = lookup("MONOSTER.STEREO_OFF")
    public static let stereoOn = lookup("MONOSTER.STEREO_ON")
    public static let monoOff = lookup("MONOSTER.MONO_OFF")
    public static let monoOn = lookup("MONOSTER.MONO_ON")
    
    // MARK: - PLAYPAUS.BMP (Status indicator)
    public static let indicatorPlaying = lookup("PLAYPAUS.IND_PLAY")
    public static let indicatorPaused = lookup("PLAYPAUS.IND_PAUSE")
    public static let indicatorStopped = lookup("PLAYPAUS.IND_STOP")
    public static let indicatorWorkingBlank = lookup("PLAYPAUS.IND_WORK_BLANK")
    public static let indicatorWorking = lookup("PLAYPAUS.IND_WORK")
    public static let indicatorWorkingAlt = lookup("PLAYPAUS.IND_WORK_ALT")
    
    // MARK: - NUMBERS.BMP (Digits 0..9 and minus sign)
    public static func digit(_ n: Int) -> SpriteSlice {
        let d = max(0, min(9, n))
        return lookup("NUMBERS.DIGIT_\(d)")
    }
    public static let minusSign = lookup("NUMBERS.MINUS")
    public static let noMinusSign = lookup("NUMBERS.NO_MINUS")
    /// NUMS_EX.BMP has a blank cell (x 90) and a minus cell (x 99) after the ten digits; the dash is the same 5x1 strip of the cell.
    /// shortcut: assumes the dash sits in the middle row as in the base skin, draw the whole 9x13 cell if a skin puts it elsewhere
    public static let numsEx = [
        minusSign.name: lookup("NUMS_EX.MINUS"),
        noMinusSign.name: lookup("NUMS_EX.NO_MINUS"),
    ]
    
    // MARK: - EQUALIZER (EQMAIN.BMP & EQ_EX.BMP)
    public static let eqWindowBg = lookup("EQMAIN.EQ_BG")
    public static let eqTitleBar = lookup("EQMAIN.EQ_TITLE")
    public static let eqTitleBarSelected = lookup("EQMAIN.EQ_TITLE_SEL")
    public static let eqCloseNormal = lookup("EQMAIN.EQ_CLOSE")
    public static let eqClosePressed = lookup("EQMAIN.EQ_CLOSE_P")
    
    public static let eqOnButtonOff = lookup("EQMAIN.EQ_ON_OFF")
    public static let eqOnButtonOffPressed = lookup("EQMAIN.EQ_ON_OFF_P")
    public static let eqOnButtonOn = lookup("EQMAIN.EQ_ON_ON")
    public static let eqOnButtonOnPressed = lookup("EQMAIN.EQ_ON_ON_P")
    
    public static let eqAutoButtonOff = lookup("EQMAIN.EQ_AUTO_OFF")
    public static let eqAutoButtonOffPressed = lookup("EQMAIN.EQ_AUTO_OFF_P")
    public static let eqAutoButtonOn = lookup("EQMAIN.EQ_AUTO_ON")
    public static let eqAutoButtonOnPressed = lookup("EQMAIN.EQ_AUTO_ON_P")
    
    public static let eqPresetsNormal = lookup("EQMAIN.EQ_PRESETS")
    public static let eqPresetsPressed = lookup("EQMAIN.EQ_PRESETS_P")
    
    public static let eqSliderThumbNormal = lookup("EQMAIN.EQ_SLID_THUMB")
    public static let eqSliderThumbPressed = lookup("EQMAIN.EQ_SLID_THUMB_P")
    
    // MARK: - EQ Sliders Background in EQMAIN.BMP (28 frames of 14x63 each, starting at x=13, y=164, 14 per row)
    public static func eqSliderBg(frame: Int) -> SpriteSlice {
        let clamped = max(0, min(27, frame))
        return lookup("EQMAIN.EQ_SLIDER_BG_\(clamped)")
    }
    
    public static let eqGraphBg = lookup("EQMAIN.EQ_GRAPH_BG")
    public static let eqGraphColors = lookup("EQMAIN.EQ_GRAPH_COLORS")
    public static let eqPreampLine = lookup("EQMAIN.EQ_PREAMP_LINE")
    
    // EQ Shade (EQ_EX.BMP)
    public static let eqShadeBg = lookup("EQ_EX.EQ_SHADE_BG")
    public static let eqShadeBgSelected = lookup("EQ_EX.EQ_SHADE_BG_SEL")
    public static let eqShadeCloseNormal = lookup("EQ_EX.EQ_SHADE_CLOSE")
    public static let eqShadeClosePressed = lookup("EQ_EX.EQ_SHADE_CLOSE_P")
    public static let eqShadeVolThumb = lookup("EQ_EX.EQ_SHADE_VOL_THUMB")
    public static let eqShadeBalThumb = lookup("EQ_EX.EQ_SHADE_BAL_THUMB")
    
    // MARK: - PLAYLIST (PLEDIT.BMP)
    public static let plTopLeft = lookup("PLEDIT.PL_TOP_LEFT")
    public static let plTopLeftSel = lookup("PLEDIT.PL_TOP_LEFT_S")
    public static let plTopTitle = lookup("PLEDIT.PL_TOP_TITLE")
    public static let plTopTitleSel = lookup("PLEDIT.PL_TOP_TITLE_S")
    public static let plTopTile = lookup("PLEDIT.PL_TOP_TILE")
    public static let plTopTileSel = lookup("PLEDIT.PL_TOP_TILE_S")
    public static let plTopRight = lookup("PLEDIT.PL_TOP_RIGHT")
    public static let plTopRightSel = lookup("PLEDIT.PL_TOP_RIGHT_S")
    
    public static let plLeftTile = lookup("PLEDIT.PL_LEFT_TILE")
    public static let plRightTile = lookup("PLEDIT.PL_RIGHT_TILE")
    
    public static let plBottomLeft = lookup("PLEDIT.PL_BOT_LEFT")
    public static let plBottomTile = lookup("PLEDIT.PL_BOT_TILE")
    public static let plBottomRight = lookup("PLEDIT.PL_BOT_RIGHT")
    
    public static let plCloseNormal = lookup("PLEDIT.PL_CLOSE")
    public static let plClosePressed = lookup("PLEDIT.PL_CLOSE_P")
    public static let plShadeNormal = lookup("PLEDIT.PL_SHADE")
    public static let plShadePressed = lookup("PLEDIT.PL_SHADE_P")
    public static let plExpandPressed = lookup("PLEDIT.PL_EXPAND_P")
    
    // Playlist Windowshade (PLEDIT.BMP)
    public static let plShadeLeft = lookup("PLEDIT.PL_SHADE_LEFT")
    public static let plShadeMiddle = lookup("PLEDIT.PL_SHADE_MID")
    public static let plShadeRightSel = lookup("PLEDIT.PL_SHADE_RIGHT_S")
    public static let plShadeRight = lookup("PLEDIT.PL_SHADE_RIGHT")
    
    /// The scrollbar groove: columns 5...12 of the right side tile, where the thumb runs
    public static let plScrollGroove = lookup("PLEDIT.PL_SCROLL_GROOVE")
    public static let plScrollHandle = lookup("PLEDIT.PL_SCROLL_THUMB")
    public static let plScrollHandleSelected = lookup("PLEDIT.PL_SCROLL_THUMB_S")
    public static let plScrollUp = lookup("PLEDIT.PL_SCROLL_UP") // or subrect
    public static let plScrollDown = lookup("PLEDIT.PL_SCROLL_DOWN")
    
    // Bottom toolbar buttons (Row 4: 0, 54, 104, 154, 204 are unpressed; 23, 77, 127, 177, 227 are pressed)
    public static let plAddFile = lookup("PLEDIT.PL_ADD_FILE")
    public static let plAddPressed = lookup("PLEDIT.PL_ADD_P")
    public static let plAddDir = lookup("PLEDIT.PL_ADD_DIR")
    public static let plAddUrl = lookup("PLEDIT.PL_ADD_URL")
    
    public static let plRemoveSel = lookup("PLEDIT.PL_REM_SEL")
    public static let plRemovePressed = lookup("PLEDIT.PL_REM_P")
    public static let plRemoveAll = lookup("PLEDIT.PL_REM_ALL")
    public static let plCrop = lookup("PLEDIT.PL_CROP")
    
    public static let plSelectAll = lookup("PLEDIT.PL_SEL_ALL")
    public static let plSelectPressed = lookup("PLEDIT.PL_SEL_P")
    public static let plSelectZero = lookup("PLEDIT.PL_SEL_ZERO")
    public static let plInvertSelection = lookup("PLEDIT.PL_INV_SEL")
    
    public static let plMiscOptions = lookup("PLEDIT.PL_MISC_OPT")
    public static let plMiscPressed = lookup("PLEDIT.PL_MISC_P")
    public static let plFileInfo = lookup("PLEDIT.PL_FILE_INFO")
    public static let plSortList = lookup("PLEDIT.PL_SORT")
    
    public static let plLoadList = lookup("PLEDIT.PL_LOAD")
    public static let plListPressed = lookup("PLEDIT.PL_LIST_P")
    public static let plSaveList = lookup("PLEDIT.PL_SAVE")
    public static let plNewList = lookup("PLEDIT.PL_NEW")
    
    // Playlist Popup Menus - Left Vertical Decorative Bars
    public static let plAddMenuBar = lookup("PLEDIT.PL_ADD_BAR")
    public static let plRemoveMenuBar = lookup("PLEDIT.PL_REM_BAR")
    public static let plSelectMenuBar = lookup("PLEDIT.PL_SEL_BAR")
    public static let plMiscMenuBar = lookup("PLEDIT.PL_MISC_BAR")
    public static let plListMenuBar = lookup("PLEDIT.PL_LIST_BAR")
    
    // Playlist Popup Menus - Selected/Hovered States
    public static let plAddUrlSelected = lookup("PLEDIT.PL_ADD_URL_S")
    public static let plAddDirSelected = lookup("PLEDIT.PL_ADD_DIR_S")
    public static let plAddFileSelected = lookup("PLEDIT.PL_ADD_FILE_S")
    
    public static let plRemoveMisc = lookup("PLEDIT.PL_REM_MISC")
    public static let plRemoveMiscSelected = lookup("PLEDIT.PL_REM_MISC_S")
    public static let plRemoveAllSelected = lookup("PLEDIT.PL_REM_ALL_S")
    public static let plCropSelected = lookup("PLEDIT.PL_CROP_S")
    public static let plRemoveSelSelected = lookup("PLEDIT.PL_REM_SEL_S")
    
    public static let plInvertSelectionSelected = lookup("PLEDIT.PL_INV_SEL_S")
    public static let plSelectZeroSelected = lookup("PLEDIT.PL_SEL_ZERO_S")
    public static let plSelectAllSelected = lookup("PLEDIT.PL_SEL_ALL_S")
    
    public static let plSortListSelected = lookup("PLEDIT.PL_SORT_S")
    public static let plFileInfoSelected = lookup("PLEDIT.PL_FILE_INFO_S")
    public static let plMiscOptionsSelected = lookup("PLEDIT.PL_MISC_OPT_S")
    
    public static let plNewListSelected = lookup("PLEDIT.PL_NEW_S")
    public static let plSaveListSelected = lookup("PLEDIT.PL_SAVE_S")
    public static let plLoadListSelected = lookup("PLEDIT.PL_LOAD_S")
}
