use colored::Color;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

static NO_COLOR: AtomicBool = AtomicBool::new(false);

pub fn set_no_color(value: bool) {
    NO_COLOR.store(value, Ordering::Relaxed);
}

pub fn is_no_color() -> bool {
    NO_COLOR.load(Ordering::Relaxed)
}

fn lowercase_cow(s: &str) -> std::borrow::Cow<'_, str> {
    if s.bytes().any(|b| b.is_ascii_uppercase()) {
        std::borrow::Cow::Owned(s.to_ascii_lowercase())
    } else {
        std::borrow::Cow::Borrowed(s)
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(untagged)]
pub enum ColorValue {
    Named(String),
    Rgb { r: u8, g: u8, b: u8 },
    Rgba { r: u8, g: u8, b: u8, a: f32 },
    Hsl { h: f32, s: f32, l: f32 },
    Hex(String),
    None,
}

impl Default for ColorValue {
    fn default() -> Self {
        ColorValue::Named("white".to_string())
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Theme {
    pub name: String,
    pub author: Option<String>,
    pub description: Option<String>,
    #[serde(default)]
    pub colors: ThemeColors,
    #[serde(default)]
    pub extensions: ExtensionColors,
    #[serde(default)]
    pub special_files: SpecialFiles,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct SpecialFiles {
    #[serde(default)]
    pub dotfiles: HashMap<String, ColorValue>,
    #[serde(default)]
    pub exact_match: HashMap<String, ColorValue>,
    #[serde(default)]
    pub patterns: HashMap<String, ColorValue>,
    #[serde(default)]
    pub folders: HashMap<String, ColorValue>,
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct ExtensionColors {
    #[serde(default)]
    pub groups: HashMap<String, Vec<String>>,
    #[serde(default)]
    pub colors: HashMap<String, ColorValue>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ThemeColors {
    #[serde(default = "default_file_color")]
    pub file: ColorValue,
    #[serde(default = "default_directory_color")]
    pub directory: ColorValue,
    #[serde(default = "default_symlink_color")]
    pub symlink: ColorValue,
    #[serde(default = "default_executable_color")]
    pub executable: ColorValue,
    #[serde(default = "default_size_color")]
    pub size: ColorValue,
    #[serde(default = "default_date_color")]
    pub date: ColorValue,
    #[serde(default = "default_user_color")]
    pub user: ColorValue,
    #[serde(default = "default_group_color")]
    pub group: ColorValue,
    #[serde(default = "default_permission_dir_color")]
    pub permission_dir: ColorValue,
    #[serde(default = "default_permission_read_color")]
    pub permission_read: ColorValue,
    #[serde(default = "default_permission_write_color")]
    pub permission_write: ColorValue,
    #[serde(default = "default_permission_exec_color")]
    pub permission_exec: ColorValue,
    #[serde(default = "default_permission_none_color")]
    pub permission_none: ColorValue,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            name: "default".to_string(),
            author: None,
            description: None,
            colors: ThemeColors::default(),
            extensions: ExtensionColors::default(),
            special_files: SpecialFiles::default(),
        }
    }
}

impl Default for ThemeColors {
    fn default() -> Self {
        Self {
            file: default_file_color(),
            directory: default_directory_color(),
            symlink: default_symlink_color(),
            executable: default_executable_color(),
            size: default_size_color(),
            date: default_date_color(),
            user: default_user_color(),
            group: default_group_color(),
            permission_dir: default_permission_dir_color(),
            permission_read: default_permission_read_color(),
            permission_write: default_permission_write_color(),
            permission_exec: default_permission_exec_color(),
            permission_none: default_permission_none_color(),
        }
    }
}

fn default_file_color() -> ColorValue {
    ColorValue::Named("white".to_string())
}
fn default_directory_color() -> ColorValue {
    ColorValue::Named("bright_blue".to_string())
}
fn default_symlink_color() -> ColorValue {
    ColorValue::Named("bright_cyan".to_string())
}
fn default_executable_color() -> ColorValue {
    ColorValue::Named("bright_green".to_string())
}
fn default_size_color() -> ColorValue {
    ColorValue::Named("green".to_string())
}
fn default_date_color() -> ColorValue {
    ColorValue::Named("bright_blue".to_string())
}
fn default_user_color() -> ColorValue {
    ColorValue::Named("cyan".to_string())
}
fn default_group_color() -> ColorValue {
    ColorValue::Named("bright_black".to_string())
}
fn default_permission_dir_color() -> ColorValue {
    ColorValue::Named("bright_blue".to_string())
}
fn default_permission_read_color() -> ColorValue {
    ColorValue::Named("bright_cyan".to_string())
}
fn default_permission_write_color() -> ColorValue {
    ColorValue::Named("bright_yellow".to_string())
}
fn default_permission_exec_color() -> ColorValue {
    ColorValue::Named("bright_red".to_string())
}
fn default_permission_none_color() -> ColorValue {
    ColorValue::Named("bright_black".to_string())
}

pub fn color_value_to_color(color_value: &ColorValue) -> Color {
    if is_no_color() {
        return Color::White;
    }

    match color_value {
        ColorValue::None => Color::White,
        ColorValue::Named(name) => str_to_color(name),
        ColorValue::Rgb { r, g, b } => Color::TrueColor {
            r: *r,
            g: *g,
            b: *b,
        },
        ColorValue::Rgba { r, g, b, a: _ } => Color::TrueColor {
            r: *r,
            g: *g,
            b: *b,
        },
        ColorValue::Hsl { h, s, l } => {
            let rgb = hsl_to_rgb(*h, *s, *l);
            Color::TrueColor {
                r: rgb.0,
                g: rgb.1,
                b: rgb.2,
            }
        }
        ColorValue::Hex(hex) => hex_to_color(hex),
    }
}

fn hex_to_color(hex: &str) -> Color {
    if let Some((r, g, b)) = parse_hex_color(hex) {
        Color::TrueColor { r, g, b }
    } else {
        Color::White
    }
}

fn parse_hex_color(hex: &str) -> Option<(u8, u8, u8)> {
    let hex = hex.trim_start_matches('#');

    match hex.len() {
        3 => {
            let r = u8::from_str_radix(&hex[0..1].repeat(2), 16).ok()?;
            let g = u8::from_str_radix(&hex[1..2].repeat(2), 16).ok()?;
            let b = u8::from_str_radix(&hex[2..3].repeat(2), 16).ok()?;
            Some((r, g, b))
        }
        6 | 8 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some((r, g, b))
        }
        _ => None,
    }
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (u8, u8, u8) {
    let h = h % 360.0;
    let s = s.clamp(0.0, 1.0);
    let l = l.clamp(0.0, 1.0);

    if s == 0.0 {
        let v = (l * 255.0) as u8;
        return (v, v, v);
    }

    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;

    let (r, g, b) = match h as u32 {
        0..=59 => (c, x, 0.0),
        60..=119 => (x, c, 0.0),
        120..=179 => (0.0, c, x),
        180..=239 => (0.0, x, c),
        240..=299 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };

    (
        ((r + m) * 255.0).round() as u8,
        ((g + m) * 255.0).round() as u8,
        ((b + m) * 255.0).round() as u8,
    )
}

pub fn str_to_color(color_str: &str) -> Color {
    if color_str.starts_with('#') {
        if let Some((r, g, b)) = parse_hex_color(color_str) {
            return Color::TrueColor { r, g, b };
        }
    }

    match lowercase_cow(color_str).as_ref() {
        "black" => Color::Black,
        "red" => Color::Red,
        "green" => Color::Green,
        "yellow" => Color::Yellow,
        "blue" => Color::Blue,
        "magenta" => Color::Magenta,
        "cyan" => Color::Cyan,
        "white" => Color::White,
        "bright_black" | "gray" | "grey" => Color::BrightBlack,
        "bright_red" => Color::BrightRed,
        "bright_green" => Color::BrightGreen,
        "bright_yellow" => Color::BrightYellow,
        "bright_blue" => Color::BrightBlue,
        "bright_magenta" => Color::BrightMagenta,
        "bright_cyan" => Color::BrightCyan,
        "bright_white" => Color::BrightWhite,
        "navy" => Color::TrueColor { r: 0, g: 0, b: 128 },
        "teal" => Color::TrueColor {
            r: 0,
            g: 128,
            b: 128,
        },
        "maroon" => Color::TrueColor { r: 128, g: 0, b: 0 },
        "purple" => Color::TrueColor {
            r: 128,
            g: 0,
            b: 128,
        },
        "olive" => Color::TrueColor {
            r: 128,
            g: 128,
            b: 0,
        },
        "silver" => Color::TrueColor {
            r: 192,
            g: 192,
            b: 192,
        },
        _ => Color::White,
    }
}

pub fn load_theme(name: &str) -> Option<Theme> {
    if name == "none" {
        return Some(Theme::default());
    }

    let theme_file = crate::utils::paths::home_dir()?
        .join(".config")
        .join("rls")
        .join("themes")
        .join(format!("{}.toml", name));

    if theme_file.exists() {
        fs::read_to_string(&theme_file)
            .ok()
            .and_then(|content| toml::from_str(&content).ok())
    } else {
        None
    }
}

/// Theme color for an entry whose kind is already known, without touching
/// the filesystem.
pub fn get_file_color_as(path: &Path, is_dir: bool) -> Color {
    let theme = crate::utils::color::get_theme();
    let filename = path.file_name().map(|name| name.to_string_lossy());
    let Some(filename) = filename.as_deref() else {
        return color_value_to_color(if is_dir {
            &theme.colors.directory
        } else {
            &theme.colors.file
        });
    };
    let compiled = compiled_theme();

    if is_dir {
        if let Some(color) = compiled.folder_exact.get(filename) {
            return *color;
        }
        if let Some((_, color)) = compiled
            .folder_prefix
            .iter()
            .find(|(pattern, _)| filename.ends_with(pattern.as_str()))
        {
            return *color;
        }
        if let Some((_, color)) = compiled
            .folder_suffix
            .iter()
            .find(|(pattern, _)| filename.starts_with(pattern.as_str()))
        {
            return *color;
        }
        return color_value_to_color(&theme.colors.directory);
    }

    if let Some(color) = compiled.exact.get(filename) {
        return *color;
    }

    if filename.starts_with('.') {
        if let Some(color) = compiled.dotfiles.get(filename) {
            return *color;
        }
    }

    if let Some(color) = compiled.patterns_exact.get(filename) {
        return *color;
    }
    if let Some((_, color)) = compiled
        .patterns_prefix
        .iter()
        .find(|(pattern, _)| filename.ends_with(pattern.as_str()))
    {
        return *color;
    }
    if let Some((_, color)) = compiled
        .patterns_suffix
        .iter()
        .find(|(pattern, _)| filename.starts_with(pattern.as_str()))
    {
        return *color;
    }

    if let Some(ext) = path.extension() {
        let ext = ext.to_string_lossy();
        if let Some(color) = extension_colors(theme).get(lowercase_cow(&ext).as_ref()) {
            return *color;
        }
    }

    color_value_to_color(&theme.colors.file)
}

/// Special-file rules pre-split by match mode and color-resolved once.
/// `*suffix` patterns match with `ends_with`, `prefix*` patterns with
/// `starts_with`; everything else is an exact name.
struct CompiledTheme {
    folder_exact: HashMap<String, Color>,
    folder_prefix: Vec<(String, Color)>,
    folder_suffix: Vec<(String, Color)>,
    exact: HashMap<String, Color>,
    dotfiles: HashMap<String, Color>,
    patterns_exact: HashMap<String, Color>,
    patterns_prefix: Vec<(String, Color)>,
    patterns_suffix: Vec<(String, Color)>,
}

fn compiled_theme() -> &'static CompiledTheme {
    static COMPILED: std::sync::LazyLock<CompiledTheme> = std::sync::LazyLock::new(|| {
        let theme = crate::utils::color::get_theme();
        let special = &theme.special_files;
        let (folder_exact, folder_prefix, folder_suffix) = split_patterns(&special.folders);
        let (patterns_exact, patterns_prefix, patterns_suffix) = split_patterns(&special.patterns);
        let exact = special
            .exact_match
            .iter()
            .map(|(name, color)| (name.clone(), color_value_to_color(color)))
            .collect();
        let dotfiles = special
            .dotfiles
            .iter()
            .map(|(name, color)| (name.clone(), color_value_to_color(color)))
            .collect();
        CompiledTheme {
            folder_exact,
            folder_prefix,
            folder_suffix,
            exact,
            dotfiles,
            patterns_exact,
            patterns_prefix,
            patterns_suffix,
        }
    });
    &COMPILED
}

fn split_patterns(
    patterns: &HashMap<String, ColorValue>,
) -> (
    HashMap<String, Color>,
    Vec<(String, Color)>,
    Vec<(String, Color)>,
) {
    let mut exact = HashMap::new();
    let mut prefix = Vec::new();
    let mut suffix = Vec::new();
    for (pattern, color_value) in patterns {
        let color = color_value_to_color(color_value);
        if let Some(rest) = pattern.strip_prefix('*') {
            prefix.push((rest.to_string(), color));
        } else if let Some(rest) = pattern.strip_suffix('*') {
            suffix.push((rest.to_string(), color));
        } else {
            exact.insert(pattern.clone(), color);
        }
    }
    (exact, prefix, suffix)
}

fn extension_colors(theme: &'static Theme) -> &'static HashMap<String, Color> {
    static EXTENSION_COLORS: OnceLock<HashMap<String, Color>> = OnceLock::new();
    EXTENSION_COLORS.get_or_init(|| {
        let mut colors = HashMap::new();
        let mut group_names: Vec<_> = theme.extensions.groups.keys().collect();
        group_names.sort();
        for group_name in group_names {
            let Some(color) = theme.extensions.colors.get(group_name) else {
                continue;
            };
            for ext in &theme.extensions.groups[group_name] {
                colors
                    .entry(ext.to_lowercase())
                    .or_insert_with(|| color_value_to_color(color));
            }
        }
        for (ext, color) in &theme.extensions.colors {
            colors.insert(ext.to_lowercase(), color_value_to_color(color));
        }
        colors
    })
}
