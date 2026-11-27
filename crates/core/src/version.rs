//! The version JSON (`versions/<id>/<id>.json`): Mojang's format, which Fabric and Quilt
//! profiles also use with `inheritsFrom`. This module reads it, merges inherited versions,
//! evaluates rules for this computer and resolves libraries to files.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::download::FileSpec;
use crate::paths::Dirs;
use crate::util;

pub const LIBRARIES_URL: &str = "https://libraries.minecraft.net/";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionJson {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inherits_from: Option<String>,
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub main_class: Option<String>,
    #[serde(default)]
    pub minecraft_arguments: Option<String>,
    #[serde(default)]
    pub arguments: Option<Arguments>,
    #[serde(default)]
    pub asset_index: Option<AssetIndexRef>,
    #[serde(default)]
    pub assets: Option<String>,
    #[serde(default)]
    pub downloads: Option<Downloads>,
    #[serde(default)]
    pub java_version: Option<JavaVersionReq>,
    #[serde(default)]
    pub libraries: Vec<Library>,
    #[serde(default)]
    pub logging: Option<Logging>,
    #[serde(default)]
    pub release_time: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<Arg>,
    #[serde(default)]
    pub jvm: Vec<Arg>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Arg {
    Plain(String),
    Ruled { rules: Vec<Rule>, value: OneOrMany },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rule {
    pub action: String,
    #[serde(default)]
    pub os: Option<OsRule>,
    #[serde(default)]
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OsRule {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub arch: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetIndexRef {
    pub id: String,
    pub url: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    #[serde(default)]
    pub total_size: Option<u64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Downloads {
    #[serde(default)]
    pub client: Option<Artifact>,
    #[serde(default)]
    pub server: Option<Artifact>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Artifact {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaVersionReq {
    #[serde(default)]
    pub component: Option<String>,
    pub major_version: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Library {
    pub name: String,
    #[serde(default)]
    pub downloads: Option<LibraryDownloads>,
    #[serde(default)]
    pub natives: Option<HashMap<String, String>>,
    #[serde(default)]
    pub rules: Option<Vec<Rule>>,
    #[serde(default)]
    pub extract: Option<Extract>,
    /// Maven repository base (Fabric, Quilt).
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryDownloads {
    #[serde(default)]
    pub artifact: Option<Artifact>,
    #[serde(default)]
    pub classifiers: Option<HashMap<String, Artifact>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Extract {
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Logging {
    #[serde(default)]
    pub client: Option<LoggingClient>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingClient {
    pub argument: String,
    pub file: LoggingFile,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoggingFile {
    pub id: String,
    pub url: String,
    pub sha1: Option<String>,
    pub size: Option<u64>,
}

/// Feature flags rules may test (`has_custom_resolution`, `is_quick_play_multiplayer`, …).
pub type Features = HashMap<String, bool>;

pub fn os_name() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux"
    }
}

/// The `${arch}` placeholder of native classifiers.
pub fn arch_bits() -> &'static str {
    if cfg!(target_pointer_width = "64") {
        "64"
    } else {
        "32"
    }
}

impl Rule {
    fn matches(&self, features: &Features) -> bool {
        if let Some(os) = &self.os {
            if let Some(name) = &os.name {
                if name != os_name() {
                    return false;
                }
            }
            if let Some(arch) = &os.arch {
                let here = match std::env::consts::ARCH {
                    "x86" => "x86",
                    "aarch64" => "arm64",
                    _ => "x86_64",
                };
                if arch != here {
                    return false;
                }
            }
            // `os.version` is a regex on the OS version ("^10\\." for Windows 10 and 11). The only
            // rules using it set compatibility properties for Windows 10+, which is what we run.
        }
        if let Some(wanted) = &self.features {
            for (k, v) in wanted {
                if features.get(k).copied().unwrap_or(false) != *v {
                    return false;
                }
            }
        }
        true
    }
}

/// Mojang's rule semantics: no rules allows; otherwise the last matching rule decides.
pub fn allowed(rules: Option<&[Rule]>, features: &Features) -> bool {
    let Some(rules) = rules else { return true };
    if rules.is_empty() {
        return true;
    }
    let mut ok = false;
    for r in rules {
        if r.matches(features) {
            ok = r.action == "allow";
        }
    }
    ok
}

/// Maven coordinates `group:artifact:version[:classifier][@ext]` to a relative path.
pub fn maven_path(name: &str) -> Result<String> {
    let (coords, ext) = match name.split_once('@') {
        Some((c, e)) => (c, e),
        None => (name, "jar"),
    };
    let parts: Vec<&str> = coords.split(':').collect();
    if parts.len() < 3 || parts.iter().any(|p| p.is_empty()) {
        bail!("Nom de bibliothèque invalide : {name}");
    }
    let group = parts[0].replace('.', "/");
    let (artifact, version) = (parts[1], parts[2]);
    let file = match parts.get(3) {
        Some(classifier) => format!("{artifact}-{version}-{classifier}.{ext}"),
        None => format!("{artifact}-{version}.{ext}"),
    };
    Ok(format!("{group}/{artifact}/{version}/{file}"))
}

/// `group:artifact[:classifier]`: two libraries with the same key are the same library.
fn library_key(name: &str) -> String {
    let coords = name.split('@').next().unwrap_or(name);
    let p: Vec<&str> = coords.split(':').collect();
    match p.len() {
        0..=2 => coords.to_string(),
        3 => format!("{}:{}", p[0], p[1]),
        _ => format!("{}:{}:{}", p[0], p[1], p[3]),
    }
}

impl VersionJson {
    pub fn read(path: &Path) -> Result<VersionJson> {
        util::read_json(path)?.with_context(|| format!("Version absente : {}", path.display()))
    }

    /// The version with everything it inherits merged in.
    pub fn load_resolved(dirs: &Dirs, id: &str) -> Result<VersionJson> {
        let mut chain = vec![VersionJson::read(&dirs.version_json(id))?];
        while let Some(parent) = chain.last().and_then(|v| v.inherits_from.clone()) {
            if chain.len() > 8 || chain.iter().any(|v| v.id == parent) {
                bail!("Héritage de versions invalide autour de {parent}");
            }
            chain.push(
                VersionJson::read(&dirs.version_json(&parent))
                    .with_context(|| format!("La version parente {parent} n'est pas installée"))?,
            );
        }
        let mut merged = chain.pop().expect("chain not empty");
        while let Some(child) = chain.pop() {
            merged = child.merge_onto(merged);
        }
        Ok(merged)
    }

    /// `self` (child) over `parent`.
    fn merge_onto(self, parent: VersionJson) -> VersionJson {
        let arguments = match (parent.arguments, self.arguments) {
            (None, None) => None,
            (Some(a), None) | (None, Some(a)) => Some(a),
            (Some(mut p), Some(c)) => {
                p.game.extend(c.game);
                p.jvm.extend(c.jvm);
                Some(p)
            }
        };
        let mut libraries = self.libraries;
        libraries.extend(parent.libraries);
        VersionJson {
            id: self.id,
            inherits_from: None,
            kind: self.kind.or(parent.kind),
            main_class: self.main_class.or(parent.main_class),
            minecraft_arguments: self.minecraft_arguments.or(parent.minecraft_arguments),
            arguments,
            asset_index: self.asset_index.or(parent.asset_index),
            assets: self.assets.or(parent.assets),
            downloads: self.downloads.or(parent.downloads),
            java_version: self.java_version.or(parent.java_version),
            libraries,
            logging: self.logging.or(parent.logging),
            release_time: self.release_time.or(parent.release_time),
        }
    }

    /// The Java major version this game needs (8 for versions that predate the field).
    pub fn java_major(&self) -> u32 {
        self.java_version.as_ref().map(|j| j.major_version).unwrap_or(8)
    }

    /// Mojang's runtime component for it (`java-runtime-delta`, `jre-legacy`…).
    pub fn java_component(&self) -> String {
        self.java_version
            .as_ref()
            .and_then(|j| j.component.clone())
            .unwrap_or_else(|| crate::java::component_for(self.java_major()).to_string())
    }

    pub fn asset_id(&self) -> String {
        self.asset_index
            .as_ref()
            .map(|a| a.id.clone())
            .or_else(|| self.assets.clone())
            .unwrap_or_else(|| "legacy".into())
    }

    /// Libraries for this computer: rules applied, duplicates removed (the first, i.e. the
    /// child's, wins), split into class-path jars and native archives to extract.
    pub fn resolve_libraries(&self, dirs: &Dirs) -> Result<ResolvedLibraries> {
        let features = Features::new();
        let mut seen = HashSet::new();
        let mut out = ResolvedLibraries::default();
        let root = dirs.libraries();
        for lib in &self.libraries {
            if !allowed(lib.rules.as_deref(), &features) {
                continue;
            }
            let native_classifier = lib
                .natives
                .as_ref()
                .and_then(|n| n.get(os_name()))
                .map(|c| c.replace("${arch}", arch_bits()));
            let key = match &native_classifier {
                Some(c) => format!("{}#{c}", library_key(&lib.name)),
                None => library_key(&lib.name),
            };
            if !seen.insert(key) {
                continue;
            }
            if let Some(classifier) = native_classifier {
                let artifact = lib
                    .downloads
                    .as_ref()
                    .and_then(|d| d.classifiers.as_ref())
                    .and_then(|c| c.get(&classifier));
                let spec = match artifact {
                    Some(a) => artifact_spec(&root, a, &format!("{}:{classifier}", lib.name))?,
                    None => {
                        let path = maven_path(&format!("{}:{classifier}", lib.name))?;
                        let base = lib.url.as_deref().unwrap_or(LIBRARIES_URL);
                        FileSpec::new(join_url(base, &path), util::safe_join(&root, &path)?, None, None)
                    }
                };
                out.natives.push(Native {
                    file: spec,
                    exclude: lib.extract.as_ref().map(|e| e.exclude.clone()).unwrap_or_default(),
                });
                // A natives-only entry (LWJGL 2's platform jars) has no class-path jar.
                if lib.downloads.as_ref().and_then(|d| d.artifact.as_ref()).is_none() {
                    continue;
                }
            }
            let spec = match lib.downloads.as_ref().and_then(|d| d.artifact.as_ref()) {
                Some(a) => artifact_spec(&root, a, &lib.name)?,
                None => {
                    let path = maven_path(&lib.name)?;
                    let base = lib.url.as_deref().unwrap_or(LIBRARIES_URL);
                    FileSpec::new(join_url(base, &path), util::safe_join(&root, &path)?, lib.sha1.clone(), lib.size)
                }
            };
            out.classpath.push(spec);
        }
        Ok(out)
    }
}

fn artifact_spec(root: &Path, a: &Artifact, name: &str) -> Result<FileSpec> {
    let path = match &a.path {
        Some(p) => p.clone(),
        None => maven_path(name)?,
    };
    Ok(FileSpec::new(a.url.clone(), util::safe_join(root, &path)?, a.sha1.clone(), a.size))
}

fn join_url(base: &str, path: &str) -> String {
    if base.ends_with('/') {
        format!("{base}{path}")
    } else {
        format!("{base}/{path}")
    }
}

#[derive(Debug, Default)]
pub struct ResolvedLibraries {
    pub classpath: Vec<FileSpec>,
    pub natives: Vec<Native>,
}

#[derive(Debug)]
pub struct Native {
    pub file: FileSpec,
    pub exclude: Vec<String>,
}

impl ResolvedLibraries {
    pub fn all_files(&self) -> Vec<FileSpec> {
        self.classpath.iter().cloned().chain(self.natives.iter().map(|n| n.file.clone())).collect()
    }
    pub fn classpath_paths(&self) -> Vec<PathBuf> {
        self.classpath.iter().map(|f| f.path.clone()).collect()
    }
}

/// Expands rule-guarded arguments into plain strings for this computer and these features.
pub fn expand_args(args: &[Arg], features: &Features) -> Vec<String> {
    let mut out = Vec::new();
    for a in args {
        match a {
            Arg::Plain(s) => out.push(s.clone()),
            Arg::Ruled { rules, value } => {
                if allowed(Some(rules), features) {
                    match value {
                        OneOrMany::One(s) => out.push(s.clone()),
                        OneOrMany::Many(v) => out.extend(v.iter().cloned()),
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maven_paths() {
        assert_eq!(maven_path("org.ow2.asm:asm:9.6").unwrap(), "org/ow2/asm/asm/9.6/asm-9.6.jar");
        assert_eq!(
            maven_path("org.lwjgl:lwjgl:3.3.1:natives-windows").unwrap(),
            "org/lwjgl/lwjgl/3.3.1/lwjgl-3.3.1-natives-windows.jar"
        );
        assert_eq!(maven_path("a.b:c:1@zip").unwrap(), "a/b/c/1/c-1.zip");
        assert!(maven_path("broken").is_err());
    }

    #[test]
    fn rules_last_match_wins() {
        let rules: Vec<Rule> = serde_json::from_str(
            r#"[{"action":"allow"},{"action":"disallow","os":{"name":"__none__"}}]"#,
        )
        .unwrap();
        assert!(allowed(Some(&rules), &Features::new()));
        let rules: Vec<Rule> = serde_json::from_str(r#"[{"action":"allow","os":{"name":"__none__"}}]"#).unwrap();
        assert!(!allowed(Some(&rules), &Features::new()));
        let rules: Vec<Rule> =
            serde_json::from_str(r#"[{"action":"allow","features":{"has_custom_resolution":true}}]"#).unwrap();
        assert!(!allowed(Some(&rules), &Features::new()));
        let mut f = Features::new();
        f.insert("has_custom_resolution".into(), true);
        assert!(allowed(Some(&rules), &f));
    }

    #[test]
    fn library_keys_ignore_versions() {
        assert_eq!(library_key("org.ow2.asm:asm:9.6"), library_key("org.ow2.asm:asm:9.7"));
        assert_ne!(library_key("org.lwjgl:lwjgl:3.3.1"), library_key("org.lwjgl:lwjgl:3.3.1:natives-windows"));
    }
}
