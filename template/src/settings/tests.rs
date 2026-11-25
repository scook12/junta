use std::{fs, path::PathBuf};

use gpui_kit::{
    App, TestAppContext,
    component::{Theme, ThemeMode, try_parse_color},
    px,
};
use tempfile::tempdir;

use super::{Appearance, Settings, reload, save_and_reload};

#[gpui_kit::test]
fn only_an_implicit_missing_file_uses_defaults(cx: &mut App) {
    gpui_kit::init(cx);
    let dir = tempdir().unwrap();
    let path = dir.path().join("new/settings.toml");
    let settings = reload(&path, false, cx).unwrap();
    assert_eq!(settings.appearance, Appearance::System);
    assert!(settings.user_on_right);
    assert!(!path.exists());
    let err = reload(&path, true, cx).unwrap_err();
    assert!(err.to_string().contains(path.to_str().unwrap()));
    assert!(save_and_reload(&path, true, &settings, cx).is_err());

    let edited = Settings {
        user_on_right: false,
        appearance: Appearance::Dark,
        ..settings
    };
    save_and_reload(&path, false, &edited, cx).unwrap();
    let restored = reload(&path, true, cx).unwrap();
    assert!(!restored.user_on_right);
    assert_eq!(Theme::global(cx).mode, ThemeMode::Dark);
}

#[gpui_kit::test]
fn save_preserves_comments_unknown_keys_and_other_editors_changes(cx: &mut App) {
    gpui_kit::init(cx);
    let dir = tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let initial = "# My settings\nappearance  = 'light'  # keep this\nuser_on_right = true\n\n[plugin]\nextra = 12 # plugin note\n";
    fs::write(&path, initial).unwrap();
    let mut edited = reload(&path, true, cx).unwrap();
    let external = initial.replace("= true", "= false").replace("12", "42");
    fs::write(&path, &external).unwrap();
    edited.appearance = Appearance::Dark;
    let applied = save_and_reload(&path, true, &edited, cx).unwrap();
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        external.replace("'light'", "\"dark\"")
    );
    assert!(!applied.user_on_right);
    assert_eq!(Theme::global(cx).mode, ThemeMode::Dark);
}

#[gpui_kit::test]
fn same_named_palette_reloads_and_clearing_it_restores_kit_defaults(cx: &mut App) {
    gpui_kit::init(cx);
    let dir = tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let theme_path = dir.path().join("palette.json");
    fs::write(
        &path,
        "appearance = 'dark'\ntheme_path = 'palette.json' # chosen locally\n",
    )
    .unwrap();
    let palette = r##"{"themes":[{"name":"Night","mode":"dark","font.size":21,"colors":{"primary.background":"#e84c69"}}]}"##;
    fs::write(&theme_path, palette).unwrap();
    reload(&path, true, cx).unwrap();
    assert_eq!(Theme::global(cx).theme_name().as_ref(), "Night");
    assert_eq!(
        Theme::global(cx).primary,
        try_parse_color("#e84c69").unwrap()
    );

    fs::write(&theme_path, palette.replace("#e84c69", "#738beb")).unwrap();
    let mut edited = reload(&path, true, cx).unwrap();
    assert_eq!(
        Theme::global(cx).primary,
        try_parse_color("#738beb").unwrap()
    );
    assert_eq!(Theme::global(cx).font_size, px(21.));

    edited.theme_path = None;
    save_and_reload(&path, true, &edited, cx).unwrap();
    assert_eq!(Theme::global(cx).theme_name().as_ref(), "Default Dark");
    assert_eq!(Theme::global(cx).font_size, px(16.));
    assert!(
        fs::read_to_string(&path)
            .unwrap()
            .contains("theme_path = \"\" # chosen locally")
    );
}

#[gpui_kit::test]
fn bad_toml_fonts_and_theme_edits_keep_disk_and_live_appearance(cx: &mut App) {
    gpui_kit::init(cx);
    let dir = tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let theme_path = dir.path().join("palette.json");
    let initial = "appearance = 'dark'\n";
    fs::write(&path, initial).unwrap();
    let current = reload(&path, true, cx).unwrap();
    let mut edited = Settings {
        appearance: Appearance::Light,
        ..current
    };
    edited.ui_font = "No such family 45BF59D9".into();
    let err = save_and_reload(&path, true, &edited, cx).unwrap_err();
    assert!(format!("{err:#}").contains("No such family 45BF59D9"));
    assert!(err.to_string().contains(path.to_str().unwrap()));
    assert_eq!(fs::read_to_string(&path).unwrap(), initial);
    assert_eq!(Theme::global(cx).mode, ThemeMode::Dark);

    edited.ui_font = "system".into();
    edited.theme_path = Some(PathBuf::from("palette.json"));
    for text in [
        "{}",
        "{ invalid",
        r##"{"themes":[{"name":"X","colors":{"foreground":"bad-color"}}]}"##,
        r#"{"themes":[{"name":"X","mode":"dark","mono_font.family":"Missing 8A43"}]}"#,
        r#"{"themes":[{"name":"X","font.size":0}]}"#,
    ] {
        fs::write(&theme_path, text).unwrap();
        let err = save_and_reload(&path, true, &edited, cx).unwrap_err();
        assert!(err.to_string().contains(theme_path.to_str().unwrap()));
        assert_eq!(fs::read_to_string(&path).unwrap(), initial);
        assert_eq!(fs::read_to_string(&theme_path).unwrap(), text);
        assert_eq!(Theme::global(cx).mode, ThemeMode::Dark);
    }
    fs::remove_file(&theme_path).unwrap();
    let err = save_and_reload(&path, true, &edited, cx).unwrap_err();
    assert!(err.to_string().contains(theme_path.to_str().unwrap()));

    for invalid in [
        "appearance = [",
        "appearance = 'twilight'",
        "user_on_right = 'yes'",
    ] {
        fs::write(&path, invalid).unwrap();
        let err = reload(&path, false, cx).unwrap_err();
        assert!(err.to_string().contains(path.to_str().unwrap()));
        assert!(save_and_reload(&path, false, &edited, cx).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), invalid);
        assert_eq!(Theme::global(cx).mode, ThemeMode::Dark);
    }
}

#[gpui_kit::test]
fn failed_replacement_does_not_switch_modes(cx: &mut App) {
    gpui_kit::init(cx);
    let dir = tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    fs::write(&path, "appearance = 'dark'\n").unwrap();
    let mut edited = reload(&path, true, cx).unwrap();
    let mut permissions = fs::metadata(&path).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&path, permissions).unwrap();
    edited.appearance = Appearance::Light;
    let err = save_and_reload(&path, true, &edited, cx).unwrap_err();
    assert!(err.to_string().contains(path.to_str().unwrap()));
    assert_eq!(Theme::global(cx).mode, ThemeMode::Dark);
    assert_eq!(fs::read_to_string(path).unwrap(), "appearance = 'dark'\n");
}

#[gpui_kit::test]
fn following_window_appearance_uses_the_already_loaded_palettes(cx: &mut TestAppContext) {
    let dir = tempdir().unwrap();
    let path = dir.path().join("settings.toml");
    let theme_path = dir.path().join("harbor.json");
    fs::write(&path, "theme_path = 'harbor.json'\n").unwrap();
    fs::write(&theme_path, include_str!("../../config/harbor.json")).unwrap();
    cx.update(gpui_kit::init);
    let settings = cx.update(|cx| reload(&path, true, cx).unwrap());
    fs::remove_file(theme_path).unwrap();
    cx.add_empty_window().update(|window, cx| {
        let (opposite, expected) = if ThemeMode::from(window.appearance()).is_dark() {
            (ThemeMode::Light, "Harbor Dark")
        } else {
            (ThemeMode::Dark, "Harbor Light")
        };
        Theme::change(opposite, None, cx);
        settings.sync_system_appearance(window, cx);
        assert_eq!(Theme::global(cx).theme_name().as_ref(), expected);
    });
}
