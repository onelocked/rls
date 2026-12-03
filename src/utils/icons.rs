use crate::utils::color::{colorize_icon_as, FileKind};
use std::borrow::Cow;
use std::path::Path;

const DEFAULT_ICON: &str = "\u{f016}";
const FOLDER_ICON: &str = "\u{f07b}";

/// Lowercases only when the input actually has uppercase ASCII, so the common
/// all-lowercase path allocates nothing.
fn lowercase(s: &str) -> Cow<'_, str> {
    if s.bytes().any(|b| b.is_ascii_uppercase()) {
        Cow::Owned(s.to_ascii_lowercase())
    } else {
        Cow::Borrowed(s)
    }
}

/// A `match` over string literals compiles to a length switch plus byte
/// comparisons: no hash map, no hashing, no per-entry allocation.
fn extension_icon(ext: &str) -> &'static str {
    match ext {
        "rs" | "rs-lib" | "rs-mod" => "\u{e7a8}",
        "js" => "\u{e781}",
        "jsx" | "tsx" | "astro" | "solid" | "next" | "remix" | "preact" => "\u{e7ba}",
        "ts" => "\u{e628}",
        "py" | "pyc" | "pyd" | "pyw" | "pipfile" => "\u{e606}",
        "ipynb" => "\u{f040}",
        "cpp" | "hpp" | "cmake" => "\u{e61d}",
        "c" | "h" => "\u{e61e}",
        "go" => "\u{e626}",
        "rb" | "erb" | "rake" | "gemfile" => "\u{e791}",
        "php" => "\u{e73d}",
        "php-old" => "\u{e73c}",
        "java" | "class" | "jar" => "\u{e738}",
        "gradle" => "\u{e70e}",
        "scala" => "\u{e737}",
        "cs" | "fs" | "vb" => "\u{e77f}",
        "swift" | "ipa" | "xcodeproj" | "pbxproj" | "storyboard" | "xib" | "swift-module" => {
            "\u{e755}"
        }
        "kt" => "\u{e634}",
        "dart" => "\u{e798}",
        "r" => "\u{e905}",
        "lua" => "\u{e620}",
        "pl" | "pm" | "t" => "\u{e769}",
        "ex" | "exs" => "\u{e62d}",
        "elm" => "\u{e62c}",
        "clj" | "cljs" => "\u{e768}",
        "coffee" | "litcoffee" => "\u{e751}",
        "hs" | "lhs" => "\u{e777}",
        "html" | "htm" | "xhtml" => "\u{f13b}",
        "css" => "\u{f13c}",
        "scss" => "\u{e749}",
        "sass" => "\u{e74b}",
        "less" => "\u{e758}",
        "styl" => "\u{e759}",
        "svg" | "png" | "jpg" | "jpeg" | "gif" | "bmp" | "tiff" | "ico" | "webp" | "avif"
        | "psd" | "ai" | "eps" | "raw" | "cr2" | "nef" | "heic" | "heif" | "fbx" | "blend"
        | "obj" | "gltf" | "glb" => "\u{f1c5}",
        "woff" | "woff2" | "ttf" | "eot" | "otf" | "fnt" | "fon" => "\u{f031}",
        "vue" | "nuxt" => "\u{fd42}",
        "svelte" => "\u{e655}",
        "angular" | "ng" => "\u{e75b}",
        "json" | "jsonc" | "json5" | "yaml" | "yml" | "toml" | "eslintrc" | "prettierrc"
        | "stylelintrc" | "babelrc" | "editorconfig" | "browserslistrc" => "\u{e60b}",
        "xml" | "config" | "makefile" => "\u{f121}",
        "ini" | "conf" | "cfg" | "sys" | "reg" | "policy" => "\u{f013}",
        "env" | "env-local" | "env-dev" | "env-prod" | "properties" | "opts" | "inf" => {
            "\u{f462}"
        }
        "dockerfile" | "dockerignore" => "\u{e7b0}",
        "git" | "gitignore" | "gitattributes" | "gitmodules" | "gitkeep" | "gitconfig" => {
            "\u{e702}"
        }
        "hg" | "hgignore" | "hgrc" => "\u{f223}",
        "svn" => "\u{f1d3}",
        "md" | "markdown" | "mdx" => "\u{f48a}",
        "txt" | "rtf" => "\u{f0f6}",
        "pdf" => "\u{f1c1}",
        "doc" | "docx" | "odt" | "pages" => "\u{f1c2}",
        "xls" | "xlsx" | "ods" | "numbers" | "csv" | "tsv" => "\u{f1c3}",
        "ppt" | "pptx" | "odp" | "keynote" => "\u{f1c4}",
        "tex" | "latex" | "texi" | "texinfo" => "\u{f034}",
        "log" | "err" => "\u{f18d}",
        "out" | "exe" | "dll" | "so" | "dylib" | "app" | "msi" | "run" | "bin" => "\u{f085}",
        "mp3" | "wav" | "ogg" | "flac" | "m4a" | "aac" | "wma" | "aiff" => "\u{f1c7}",
        "mp4" | "avi" | "mkv" | "mov" | "wmv" | "flv" | "webm" | "m4v" | "3gp" | "ogv" => {
            "\u{f1c8}"
        }
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "iso" | "dmg" | "tgz" | "lz"
        | "tlz" | "cpio" | "cab" => "\u{f1c6}",
        "sql" | "db" | "sqlite" | "sqlite3" | "mdb" | "accdb" | "rdb" | "pgsql" | "mongodb"
        | "dat" | "arff" | "parquet" | "arrow" => "\u{f1c0}",
        "key" | "pub" | "pem" | "crt" | "cer" | "ca" | "p12" | "pfx" | "asc" | "gpg" | "ssh"
        | "keystore" | "jks" | "kdbx" => "\u{f084}",
        "tf" | "tfstate" | "tfvars" | "hcl" | "yaml-tmpl" | "helmfile" | "kubernetes" | "k8s" => {
            "\u{e7b2}"
        }
        "unity" | "prefab" | "unitypackage" => "\u{e721}",
        "sh" | "bash" | "zsh" | "fish" | "ps1" | "psm1" | "psd1" | "bat" | "cmd" => "\u{f120}",
        "vscode" | "vscodeignore" | "code-workspace" => "\u{e70c}",
        "sublime-project" | "sublime-workspace" => "\u{e7aa}",
        "idea" | "iml" => "\u{e7b5}",
        "stl" | "gcode" | "3mf" => "\u{f1b3}",
        "bak" | "bkp" | "backup" => "\u{f0c7}",
        "tmp" | "temp" | "swp" | "swo" | "swn" => "\u{f1c9}",
        "patch" | "diff" => "\u{f440}",
        "todo" => "\u{f14a}",
        "changelog" => "\u{f07c}",
        "license" | "licence" | "copying" => "\u{f048}",
        "contributing" => "\u{f09b}",
        "authors" | "owners" | "credits" => "\u{f0c0}",
        "donors" => "\u{f004}",
        "lnk" | "url" | "webloc" | "alias" => "\u{f0c1}",
        "vbox" | "vmdk" | "vdi" | "ova" | "ovf" => "\u{f108}",
        "nix" | "nix-shell" => "\u{f313}",
        _ => DEFAULT_ICON,
    }
}

pub fn get_icon_as(path: &Path, is_dir: bool) -> &'static str {
    if is_dir {
        return folder_icon(path);
    }

    let filename = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let filename = lowercase(filename);
    if let Some(icon) = special_file_icon(&filename) {
        return icon;
    }

    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    extension_icon(&lowercase(extension))
}

fn folder_icon(path: &Path) -> &'static str {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    match lowercase(name).as_ref() {
        "src" | "source" => "\u{f121}",
        "dist" | "build" | "target" => "\u{f0e7}",
        "node_modules" => "\u{e718}",
        ".git" => "\u{e725}",
        "public" | "www" => "\u{f0c0}",
        "private" => "\u{f023}",
        "images" | "img" => "\u{f1c5}",
        "docs" | "documentation" => "\u{f02d}",
        _ => FOLDER_ICON,
    }
}

/// Overrides the extension lookup for names that would otherwise get a generic
/// icon. The `.nix` files need no entry here: their extension already matches.
fn special_file_icon(filename: &str) -> Option<&'static str> {
    match filename {
        "cargo.toml" => Some("\u{e7a8}"),
        "package.json" => Some("\u{e781}"),
        "dockerfile" | "docker-compose.yml" => Some("\u{e7b0}"),
        ".gitignore" | ".gitattributes" | ".gitmodules" => Some("\u{e702}"),
        "makefile" | "cmake" => Some("\u{f085}"),
        ".env" | ".env.local" | ".env.development" => Some("\u{f462}"),
        "readme.md" | "readme.txt" | "readme" => Some("\u{f48a}"),
        f if f.starts_with("test.") => Some("\u{f45e}"),
        f if f.ends_with(".test.js") || f.ends_with(".test.ts") => Some("\u{f45e}"),
        f if f.ends_with(".spec.js") || f.ends_with(".spec.ts") => Some("\u{f45e}"),
        f if f.ends_with("rc") || f.ends_with(".config.js") || f.ends_with(".config.ts") => {
            Some("\u{f013}")
        }
        _ => None,
    }
}

/// Prefixes an already-colored name with an icon styled for `kind`.
pub fn format_with_icon_as(path: &Path, kind: FileKind, name: String, show_icons: bool) -> String {
    if !show_icons {
        return name;
    }
    // Symlinks get the icon of the link itself, not of a target directory.
    let icon = get_icon_as(path, kind == FileKind::Directory);
    format!("{} {}", colorize_icon_as(icon, path, kind), name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_is_case_insensitive() {
        assert_eq!(get_icon_as(Path::new("main.RS"), false), "\u{e7a8}");
        assert_eq!(get_icon_as(Path::new("PHOTO.PNG"), false), "\u{f1c5}");
    }

    #[test]
    fn special_names_override_the_extension() {
        assert_eq!(get_icon_as(Path::new("Cargo.toml"), false), "\u{e7a8}");
        assert_eq!(get_icon_as(Path::new("package.json"), false), "\u{e781}");
        assert_eq!(get_icon_as(Path::new(".GITIGNORE"), false), "\u{e702}");
        assert_eq!(get_icon_as(Path::new("flake.nix"), false), "\u{f313}");
    }

    #[test]
    fn unknown_extension_and_folder_use_defaults() {
        assert_eq!(get_icon_as(Path::new("notes.unknownext"), false), DEFAULT_ICON);
        assert_eq!(get_icon_as(Path::new("src"), true), "\u{f121}");
        assert_eq!(get_icon_as(Path::new("random-dir"), true), FOLDER_ICON);
    }
}
