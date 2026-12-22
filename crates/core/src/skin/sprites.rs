use serde::Serialize;

/// Logical coordinates, independent of the sheet's pixel density.
#[derive(Serialize)]
pub struct Sprite {
    pub name: String,
    pub sheet: &'static str,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

pub fn catalog() -> Vec<Sprite> {
    let mut sprites = Vec::new();
    let mut add = |name: &str, sheet, x, y, width, height| {
        sprites.push(Sprite {
            name: name.into(),
            sheet,
            x,
            y,
            width,
            height,
        })
    };
    add("MAIN_BG", "MAIN", 0, 0, 275, 116);
    add("PREV", "CBUTTONS", 0, 0, 23, 18);
    add("PREV_P", "CBUTTONS", 0, 18, 23, 18);
    add("PLAY", "CBUTTONS", 23, 0, 23, 18);
    add("PLAY_P", "CBUTTONS", 23, 18, 23, 18);
    add("PAUSE", "CBUTTONS", 46, 0, 23, 18);
    add("PAUSE_P", "CBUTTONS", 46, 18, 23, 18);
    add("STOP", "CBUTTONS", 69, 0, 23, 18);
    add("STOP_P", "CBUTTONS", 69, 18, 23, 18);
    add("NEXT", "CBUTTONS", 92, 0, 22, 18);
    add("NEXT_P", "CBUTTONS", 92, 18, 22, 18);
    add("EJECT", "CBUTTONS", 114, 0, 22, 16);
    add("EJECT_P", "CBUTTONS", 114, 16, 22, 16);
    add("TITLEBAR", "TITLEBAR", 27, 15, 275, 14);
    add("TITLEBAR_SEL", "TITLEBAR", 27, 0, 275, 14);
    add("OPTIONS", "TITLEBAR", 0, 0, 9, 9);
    add("OPTIONS_P", "TITLEBAR", 0, 9, 9, 9);
    add("MINIMIZE", "TITLEBAR", 9, 0, 9, 9);
    add("MINIMIZE_P", "TITLEBAR", 9, 9, 9, 9);
    add("SHADE", "TITLEBAR", 0, 18, 9, 9);
    add("SHADE_P", "TITLEBAR", 9, 18, 9, 9);
    add("CLOSE", "TITLEBAR", 18, 0, 9, 9);
    add("CLOSE_P", "TITLEBAR", 18, 9, 9, 9);
    add("CLUTTER_BG", "TITLEBAR", 304, 0, 8, 43);
    add("CLUTTER_BG_HIDDEN", "TITLEBAR", 312, 0, 8, 43);
    add("CLUTTER_O", "TITLEBAR", 304, 47, 8, 8);
    add("CLUTTER_A", "TITLEBAR", 312, 55, 8, 7);
    add("CLUTTER_I", "TITLEBAR", 320, 62, 8, 7);
    add("CLUTTER_D", "TITLEBAR", 328, 69, 8, 8);
    add("CLUTTER_V", "TITLEBAR", 336, 77, 8, 7);
    add("MAIN_SHADE_BG", "TITLEBAR", 27, 42, 275, 14);
    add("MAIN_SHADE_BG_SEL", "TITLEBAR", 27, 29, 275, 14);
    add("MAIN_SHADE_BTN_SEL", "TITLEBAR", 0, 27, 9, 9);
    add("MAIN_SHADE_BTN_SEL_P", "TITLEBAR", 9, 27, 9, 9);
    add("MAIN_SHADE_POS_BG", "TITLEBAR", 0, 36, 17, 7);
    add("MAIN_SHADE_POS_THUMB", "TITLEBAR", 20, 36, 3, 7);
    add("MAIN_SHADE_POS_THUMB_L", "TITLEBAR", 17, 36, 3, 7);
    add("MAIN_SHADE_POS_THUMB_R", "TITLEBAR", 23, 36, 3, 7);
    add("VOL_THUMB", "VOLUME", 15, 422, 14, 11);
    add("VOL_THUMB_P", "VOLUME", 0, 422, 14, 11);
    add("BAL_THUMB", "BALANCE", 15, 422, 14, 11);
    add("BAL_THUMB_P", "BALANCE", 0, 422, 14, 11);
    add("POS_BG", "POSBAR", 0, 0, 248, 10);
    add("POS_THUMB", "POSBAR", 248, 0, 29, 10);
    add("POS_THUMB_P", "POSBAR", 278, 0, 29, 10);
    add("SHUF_OFF", "SHUFREP", 28, 0, 47, 15);
    add("SHUF_OFF_P", "SHUFREP", 28, 15, 47, 15);
    add("SHUF_ON", "SHUFREP", 28, 30, 47, 15);
    add("SHUF_ON_P", "SHUFREP", 28, 45, 47, 15);
    add("REP_OFF", "SHUFREP", 0, 0, 28, 15);
    add("REP_OFF_P", "SHUFREP", 0, 15, 28, 15);
    add("REP_ON", "SHUFREP", 0, 30, 28, 15);
    add("REP_ON_P", "SHUFREP", 0, 45, 28, 15);
    add("EQ_OFF", "SHUFREP", 0, 61, 23, 12);
    add("EQ_ON", "SHUFREP", 0, 73, 23, 12);
    add("EQ_OFF_P", "SHUFREP", 46, 61, 23, 12);
    add("EQ_ON_P", "SHUFREP", 46, 73, 23, 12);
    add("PL_OFF", "SHUFREP", 23, 61, 23, 12);
    add("PL_ON", "SHUFREP", 23, 73, 23, 12);
    add("PL_OFF_P", "SHUFREP", 69, 61, 23, 12);
    add("PL_ON_P", "SHUFREP", 69, 73, 23, 12);
    add("STEREO_OFF", "MONOSTER", 0, 12, 29, 12);
    add("STEREO_ON", "MONOSTER", 0, 0, 29, 12);
    add("MONO_OFF", "MONOSTER", 29, 12, 27, 12);
    add("MONO_ON", "MONOSTER", 29, 0, 27, 12);
    add("IND_PLAY", "PLAYPAUS", 0, 0, 9, 9);
    add("IND_PAUSE", "PLAYPAUS", 9, 0, 9, 9);
    add("IND_STOP", "PLAYPAUS", 18, 0, 9, 9);
    add("IND_WORK_BLANK", "PLAYPAUS", 27, 0, 3, 9);
    add("IND_WORK", "PLAYPAUS", 36, 0, 3, 9);
    add("IND_WORK_ALT", "PLAYPAUS", 39, 0, 3, 9);
    add("MINUS", "NUMBERS", 20, 6, 5, 1);
    add("NO_MINUS", "NUMBERS", 9, 6, 5, 1);
    add("MINUS", "NUMS_EX", 101, 6, 5, 1);
    add("NO_MINUS", "NUMS_EX", 92, 6, 5, 1);
    add("EQ_BG", "EQMAIN", 0, 0, 275, 116);
    add("EQ_TITLE", "EQMAIN", 0, 149, 275, 14);
    add("EQ_TITLE_SEL", "EQMAIN", 0, 134, 275, 14);
    add("EQ_CLOSE", "EQMAIN", 0, 116, 9, 9);
    add("EQ_CLOSE_P", "EQMAIN", 0, 125, 9, 9);
    add("EQ_ON_OFF", "EQMAIN", 10, 119, 26, 12);
    add("EQ_ON_OFF_P", "EQMAIN", 128, 119, 26, 12);
    add("EQ_ON_ON", "EQMAIN", 69, 119, 26, 12);
    add("EQ_ON_ON_P", "EQMAIN", 187, 119, 26, 12);
    add("EQ_AUTO_OFF", "EQMAIN", 36, 119, 32, 12);
    add("EQ_AUTO_OFF_P", "EQMAIN", 154, 119, 32, 12);
    add("EQ_AUTO_ON", "EQMAIN", 95, 119, 32, 12);
    add("EQ_AUTO_ON_P", "EQMAIN", 213, 119, 32, 12);
    add("EQ_PRESETS", "EQMAIN", 224, 164, 44, 12);
    add("EQ_PRESETS_P", "EQMAIN", 224, 176, 44, 12);
    add("EQ_SLID_THUMB", "EQMAIN", 0, 164, 11, 11);
    add("EQ_SLID_THUMB_P", "EQMAIN", 0, 176, 11, 11);
    add("EQ_GRAPH_BG", "EQMAIN", 0, 294, 113, 19);
    add("EQ_GRAPH_COLORS", "EQMAIN", 115, 294, 1, 19);
    add("EQ_PREAMP_LINE", "EQMAIN", 0, 314, 113, 1);
    add("EQ_SHADE_BG", "EQ_EX", 0, 15, 275, 14);
    add("EQ_SHADE_BG_SEL", "EQ_EX", 0, 0, 275, 14);
    add("EQ_SHADE_CLOSE", "EQ_EX", 11, 38, 9, 9);
    add("EQ_SHADE_CLOSE_P", "EQ_EX", 11, 47, 9, 9);
    add("EQ_SHADE_VOL_THUMB", "EQ_EX", 4, 30, 3, 7);
    add("EQ_SHADE_BAL_THUMB", "EQ_EX", 14, 30, 3, 7);
    add("PL_TOP_LEFT", "PLEDIT", 0, 21, 25, 20);
    add("PL_TOP_LEFT_S", "PLEDIT", 0, 0, 25, 20);
    add("PL_TOP_TITLE", "PLEDIT", 26, 21, 100, 20);
    add("PL_TOP_TITLE_S", "PLEDIT", 26, 0, 100, 20);
    add("PL_TOP_TILE", "PLEDIT", 127, 21, 25, 20);
    add("PL_TOP_TILE_S", "PLEDIT", 127, 0, 25, 20);
    add("PL_TOP_RIGHT", "PLEDIT", 153, 21, 25, 20);
    add("PL_TOP_RIGHT_S", "PLEDIT", 153, 0, 25, 20);
    add("PL_LEFT_TILE", "PLEDIT", 0, 42, 12, 29);
    add("PL_RIGHT_TILE", "PLEDIT", 31, 42, 20, 29);
    add("PL_BOT_LEFT", "PLEDIT", 0, 72, 125, 38);
    add("PL_BOT_TILE", "PLEDIT", 179, 0, 25, 38);
    add("PL_BOT_RIGHT", "PLEDIT", 126, 72, 150, 38);
    add("PL_CLOSE", "PLEDIT", 52, 42, 9, 9);
    add("PL_CLOSE_P", "PLEDIT", 52, 42, 9, 9);
    add("PL_SHADE", "PLEDIT", 62, 42, 9, 9);
    add("PL_SHADE_P", "PLEDIT", 62, 42, 9, 9);
    add("PL_EXPAND_P", "PLEDIT", 150, 42, 9, 9);
    add("PL_SHADE_LEFT", "PLEDIT", 72, 42, 25, 14);
    add("PL_SHADE_MID", "PLEDIT", 72, 57, 25, 14);
    add("PL_SHADE_RIGHT_S", "PLEDIT", 99, 42, 50, 14);
    add("PL_SHADE_RIGHT", "PLEDIT", 99, 57, 50, 14);
    add("PL_SCROLL_GROOVE", "PLEDIT", 36, 42, 8, 29);
    add("PL_SCROLL_THUMB", "PLEDIT", 52, 53, 8, 18);
    add("PL_SCROLL_THUMB_S", "PLEDIT", 61, 53, 8, 18);
    add("PL_SCROLL_UP", "PLEDIT", 0, 42, 8, 5);
    add("PL_SCROLL_DOWN", "PLEDIT", 0, 47, 8, 5);
    add("PL_ADD_FILE", "PLEDIT", 0, 149, 22, 18);
    add("PL_ADD_P", "PLEDIT", 23, 149, 22, 18);
    add("PL_ADD_DIR", "PLEDIT", 0, 130, 22, 18);
    add("PL_ADD_URL", "PLEDIT", 0, 111, 22, 18);
    add("PL_REM_SEL", "PLEDIT", 54, 149, 22, 18);
    add("PL_REM_P", "PLEDIT", 77, 149, 22, 18);
    add("PL_REM_ALL", "PLEDIT", 54, 111, 22, 18);
    add("PL_CROP", "PLEDIT", 54, 130, 22, 18);
    add("PL_SEL_ALL", "PLEDIT", 104, 149, 22, 18);
    add("PL_SEL_P", "PLEDIT", 127, 149, 22, 18);
    add("PL_SEL_ZERO", "PLEDIT", 104, 130, 22, 18);
    add("PL_INV_SEL", "PLEDIT", 104, 111, 22, 18);
    add("PL_MISC_OPT", "PLEDIT", 154, 149, 22, 18);
    add("PL_MISC_P", "PLEDIT", 177, 149, 22, 18);
    add("PL_FILE_INFO", "PLEDIT", 154, 130, 22, 18);
    add("PL_SORT", "PLEDIT", 154, 111, 22, 18);
    add("PL_LOAD", "PLEDIT", 204, 149, 22, 18);
    add("PL_LIST_P", "PLEDIT", 227, 149, 22, 18);
    add("PL_SAVE", "PLEDIT", 204, 130, 22, 18);
    add("PL_NEW", "PLEDIT", 204, 111, 22, 18);
    add("PL_ADD_BAR", "PLEDIT", 48, 111, 3, 54);
    add("PL_REM_BAR", "PLEDIT", 100, 111, 3, 72);
    add("PL_SEL_BAR", "PLEDIT", 150, 111, 3, 54);
    add("PL_MISC_BAR", "PLEDIT", 200, 111, 3, 54);
    add("PL_LIST_BAR", "PLEDIT", 250, 111, 3, 54);
    add("PL_ADD_URL_S", "PLEDIT", 23, 111, 22, 18);
    add("PL_ADD_DIR_S", "PLEDIT", 23, 130, 22, 18);
    add("PL_ADD_FILE_S", "PLEDIT", 23, 149, 22, 18);
    add("PL_REM_MISC", "PLEDIT", 54, 168, 22, 18);
    add("PL_REM_MISC_S", "PLEDIT", 77, 168, 22, 18);
    add("PL_REM_ALL_S", "PLEDIT", 77, 111, 22, 18);
    add("PL_CROP_S", "PLEDIT", 77, 130, 22, 18);
    add("PL_REM_SEL_S", "PLEDIT", 77, 149, 22, 18);
    add("PL_INV_SEL_S", "PLEDIT", 127, 111, 22, 18);
    add("PL_SEL_ZERO_S", "PLEDIT", 127, 130, 22, 18);
    add("PL_SEL_ALL_S", "PLEDIT", 127, 149, 22, 18);
    add("PL_SORT_S", "PLEDIT", 177, 111, 22, 18);
    add("PL_FILE_INFO_S", "PLEDIT", 177, 130, 22, 18);
    add("PL_MISC_OPT_S", "PLEDIT", 177, 149, 22, 18);
    add("PL_NEW_S", "PLEDIT", 227, 111, 22, 18);
    add("PL_SAVE_S", "PLEDIT", 227, 130, 22, 18);
    add("PL_LOAD_S", "PLEDIT", 227, 149, 22, 18);
    for frame in 0..28 {
        add(&format!("VOL_BG_{frame}"), "VOLUME", 0, frame * 15, 68, 13);
        add(&format!("BAL_BG_{frame}"), "BALANCE", 9, frame * 15, 38, 13);
        add(
            &format!("EQ_SLIDER_BG_{frame}"),
            "EQMAIN",
            13 + (frame % 14) * 15,
            164 + (frame / 14) * 65,
            14,
            63,
        );
    }
    for digit in 0..10 {
        add(&format!("DIGIT_{digit}"), "NUMBERS", digit * 9, 0, 9, 13);
    }
    sprites
}
