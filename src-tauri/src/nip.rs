//! NVIDIA Profile Inspector exports (`.nip`) that a player brings in for the Smooth Motion section.
//!
//! A file is read (UTF-16 with a BOM, as NVPI writes it, or UTF-8), checked, and written back out in
//! FurrVI's own form before NVPI imports it:
//! - only profiles for FurrVI's game executables (`furrvi-mid.exe`, `furrvi-high.exe`,
//!   `furrvi-custom.exe`) are accepted, so an import can never touch another game's profile;
//! - each executable's settings go into FurrVI's own profile for it (the same name the preset uses),
//!   because an executable can only belong to one driver profile and a renamed copy would clash;
//! - only plain `Dword` (number) and `String` settings are carried over, every value is re-escaped,
//!   and anything else in the file is dropped.

use once_cell::sync::Lazy;
use regex::Regex;
use serde::Serialize;

/// FurrVI's executables and the tier each one is.
pub const EXECUTABLES: [(&str, &str); 6] = [("furrvi-mid.exe", "MID"), ("furrvi-high.exe", "HIGH"), ("furrvi-custom.exe", "CUSTOM"), ("darner.exe", "MAX"), ("larp.exe", "ASTRA"), ("vodka.exe", "VODKA")];
const MAX_BYTES: usize = 512 * 1024;
const MAX_SETTINGS: usize = 400;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NipSetting {
    pub id: u32,
    /// what FurrVI calls it, when FurrVI knows the setting
    pub label: Option<String>,
    pub value: String,
    pub value_type: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NipProfile {
    /// the name in the file
    pub source_name: String,
    /// the FurrVI profile it is merged into
    pub name: String,
    pub executable: String,
    pub tier: String,
    pub settings: Vec<NipSetting>,
}

/// The FurrVI profile (name, executable, tier, settings) is what identifies it: `source_name` is only where it was
/// read from, and the written-back file carries the FurrVI name, so it is not compared.
impl PartialEq for NipProfile {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && self.executable == other.executable && self.tier == other.tier && self.settings == other.settings
    }
}

pub fn profile_name(tier: &str) -> String {
    format!("FurrVI {tier} - Smooth Motion No Edge Bars")
}

fn label(id: u32) -> Option<String> {
    Some(
        match id {
            crate::nvidia_drs::SM_ENABLE => "Smooth Motion",
            crate::nvidia_drs::SM_APIS => "Smooth Motion APIs",
            crate::nvidia_drs::SM_DEBUG_BARS => "Edge debug bars",
            _ => return None,
        }
        .into(),
    )
}

/// The file's text: NVPI writes UTF-16 LE with a BOM; a hand-edited copy may be UTF-8.
pub fn decode(bytes: &[u8]) -> Result<String, String> {
    if bytes.len() > MAX_BYTES {
        return Err("That file is too big to be a profile export (over 512 KB).".into());
    }
    let utf16 = |be: bool, body: &[u8]| {
        let units: Vec<u16> = body.chunks_exact(2).map(|c| if be { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) }).collect();
        String::from_utf16(&units).map_err(|_| "The file isn't valid UTF-16 text.".to_string())
    };
    match bytes {
        [0xFF, 0xFE, rest @ ..] => utf16(false, rest),
        [0xFE, 0xFF, rest @ ..] => utf16(true, rest),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8(rest.to_vec()).map_err(|_| "The file isn't valid UTF-8 text.".into()),
        _ => String::from_utf8(bytes.to_vec()).map_err(|_| "This doesn't look like an NVIDIA Profile Inspector export (.nip).".into()),
    }
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}
fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

static PROFILE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?s)<Profile>(.*?)</Profile>").unwrap());
static NAME: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?s)<ProfileName>(.*?)</ProfileName>").unwrap());
static EXES: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?s)<Executeables>(.*?)</Executeables>").unwrap());
static EXE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?s)<string>(.*?)</string>").unwrap());
static SETTING: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?s)<ProfileSetting>(.*?)</ProfileSetting>").unwrap());
static ID: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?s)<SettingID>\s*(\d+)\s*</SettingID>").unwrap());
static VALUE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?s)<SettingValue>(.*?)</SettingValue>|<SettingValue\s*/>").unwrap());
static KIND: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?s)<ValueType>\s*(\w+)\s*</ValueType>").unwrap());

/// What an export would change: FurrVI's profiles it sets, and the other programs it was made for
/// (whose settings are only applied when the player picks a FurrVI build to aim them at).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NipPreview {
    pub profiles: Vec<NipProfile>,
    pub foreign: Vec<String>,
}

fn merge_into(out: &mut Vec<NipProfile>, source_name: &str, exe_name: &str, tier: &str, settings: &[NipSetting]) {
    // the same executable twice: the later settings win, as they would in NVPI
    if let Some(existing) = out.iter_mut().find(|p| p.executable == exe_name) {
        for s in settings {
            match existing.settings.iter_mut().find(|e| e.id == s.id) {
                Some(e) => *e = s.clone(),
                None => existing.settings.push(s.clone()),
            }
        }
    } else {
        out.push(NipProfile { source_name: source_name.into(), name: profile_name(tier), executable: exe_name.into(), tier: tier.into(), settings: settings.to_vec() });
    }
}

/// Reads and checks an export, one entry per FurrVI executable it sets. With `targets` (FurrVI
/// executables), every profile's settings go to those instead of the programs named in the file.
pub fn parse(text: &str, targets: &[String]) -> Result<NipPreview, String> {
    let targets: Vec<(&str, &str)> = targets
        .iter()
        .map(|t| EXECUTABLES.iter().find(|(e, _)| e.eq_ignore_ascii_case(t)).copied().ok_or_else(|| format!("{t} isn't one of FurrVI's builds.")))
        .collect::<Result<_, _>>()?;
    let mut foreign: Vec<String> = Vec::new();
    if !text.contains("<ArrayOfProfile") {
        return Err("This doesn't look like an NVIDIA Profile Inspector export (.nip).".into());
    }
    let mut out: Vec<NipProfile> = Vec::new();
    let blocks: Vec<&str> = PROFILE.captures_iter(text).map(|c| c.get(1).unwrap().as_str()).collect();
    if blocks.is_empty() {
        return Err("The file has no profiles in it.".into());
    }
    for block in blocks {
        let source_name = NAME.captures(block).map(|c| unescape(c[1].trim())).unwrap_or_default();
        let exes: Vec<String> = EXES
            .captures(block)
            .map(|c| EXE.captures_iter(&c[1]).map(|e| unescape(e[1].trim())).filter(|e| !e.is_empty()).collect())
            .unwrap_or_default();
        if exes.is_empty() && targets.is_empty() {
            return Err(format!("The profile \"{source_name}\" isn't attached to any program. Export it from the FurrVI profile in NVIDIA Profile Inspector."));
        }
        let mut settings = Vec::new();
        for s in SETTING.captures_iter(block).map(|c| c.get(1).unwrap().as_str()) {
            let id: u32 = ID
                .captures(s)
                .and_then(|c| c[1].parse().ok())
                .ok_or_else(|| format!("A setting in \"{source_name}\" has no valid ID."))?;
            let kind = KIND.captures(s).map(|c| c[1].to_string()).unwrap_or_else(|| "Dword".into());
            let raw = VALUE.captures(s).and_then(|c| c.get(1)).map(|m| unescape(m.as_str().trim())).unwrap_or_default();
            let value = match kind.as_str() {
                "Dword" => {
                    let v = raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X")).map(|h| u32::from_str_radix(h, 16)).unwrap_or_else(|| raw.parse::<u32>());
                    v.map_err(|_| format!("Setting {id} in \"{source_name}\" has a value that isn't a number: \"{raw}\"."))?.to_string()
                }
                "String" => raw,
                other => return Err(format!("Setting {id} in \"{source_name}\" is a {other} value; FurrVI only imports number and text settings.")),
            };
            settings.push(NipSetting { id, label: label(id), value, value_type: kind });
        }
        if settings.is_empty() {
            return Err(format!("The profile \"{source_name}\" has no settings to apply."));
        }
        if settings.len() > MAX_SETTINGS {
            return Err(format!("The profile \"{source_name}\" has more settings than a profile export should ({}).", settings.len()));
        }
        if !targets.is_empty() {
            for (exe_name, tier) in &targets {
                merge_into(&mut out, &source_name, exe_name, tier, &settings);
            }
            continue;
        }
        for exe in exes {
            match EXECUTABLES.iter().find(|(e, _)| e.eq_ignore_ascii_case(&exe)) {
                Some((exe_name, tier)) => merge_into(&mut out, &source_name, exe_name, tier, &settings),
                // another program's profile: never applied to it; the player may aim it at a FurrVI build
                None if !foreign.iter().any(|f| f.eq_ignore_ascii_case(&exe)) => foreign.push(exe),
                None => {}
            }
        }
    }
    Ok(NipPreview { profiles: out, foreign })
}

/// The checked profiles written back out as an NVPI import (UTF-16 LE with a BOM).
pub fn render(profiles: &[NipProfile]) -> Vec<u8> {
    let mut text = String::from("<?xml version=\"1.0\" encoding=\"utf-16\"?>\r\n<ArrayOfProfile>\r\n");
    for p in profiles {
        text += &format!("  <Profile>\r\n    <ProfileName>{}</ProfileName>\r\n    <Executeables>\r\n      <string>{}</string>\r\n    </Executeables>\r\n    <Settings>\r\n", escape(&p.name), escape(&p.executable));
        for s in &p.settings {
            text += &format!(
                "      <ProfileSetting>\r\n        <SettingNameInfo />\r\n        <SettingID>{}</SettingID>\r\n        <SettingValue>{}</SettingValue>\r\n        <ValueType>{}</ValueType>\r\n      </ProfileSetting>\r\n",
                s.id,
                escape(&s.value),
                s.value_type
            );
        }
        text += "    </Settings>\r\n    <ExecutableFindFiles />\r\n  </Profile>\r\n";
    }
    text += "</ArrayOfProfile>\r\n";
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    // the player's own export, as NVPI wrote it
    const MID: &str = r#"<?xml version="1.0" encoding="utf-16"?>
<ArrayOfProfile>
  <Profile>
    <ProfileName>FurrVI MID - Smooth Motion No Edge Bars</ProfileName>
    <Executeables>
      <string>furrvi-mid.exe</string>
    </Executeables>
    <Settings>
      <ProfileSetting>
        <SettingNameInfo />
        <SettingID>2954595074</SettingID>
        <SettingValue>0</SettingValue>
        <ValueType>Dword</ValueType>
      </ProfileSetting>
      <ProfileSetting>
        <SettingNameInfo />
        <SettingID>2966161525</SettingID>
        <SettingValue>1</SettingValue>
        <ValueType>Dword</ValueType>
      </ProfileSetting>
      <ProfileSetting>
        <SettingNameInfo>PLACEHOLDER</SettingNameInfo>
        <SettingID>2966652096</SettingID>
        <SettingValue>1</SettingValue>
        <ValueType>Dword</ValueType>
      </ProfileSetting>
    </Settings>
    <ExecutableFindFiles />
  </Profile>
</ArrayOfProfile>"#;

    fn utf16(text: &str) -> Vec<u8> {
        let mut b = vec![0xFF, 0xFE];
        b.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        b
    }

    #[test]
    fn reads_an_nvpi_export_and_writes_it_back() {
        let p = parse(&decode(&utf16(MID)).unwrap(), &[]).unwrap().profiles;
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].executable, "furrvi-mid.exe");
        assert_eq!(p[0].name, "FurrVI MID - Smooth Motion No Edge Bars");
        let ids: Vec<(u32, &str)> = p[0].settings.iter().map(|s| (s.id, s.value.as_str())).collect();
        assert_eq!(ids, [(crate::nvidia_drs::SM_DEBUG_BARS, "0"), (crate::nvidia_drs::SM_APIS, "1"), (crate::nvidia_drs::SM_ENABLE, "1")]);
        assert_eq!(p[0].settings[2].label.as_deref(), Some("Smooth Motion"));
        // what FurrVI writes reads back the same
        assert_eq!(parse(&decode(&render(&p)).unwrap(), &[]).unwrap().profiles, p);
    }

    #[test]
    fn renamed_profiles_go_into_furrvis_own() {
        let text = MID.replace("FurrVI MID - Smooth Motion No Edge Bars", "my tweaks").replace("furrvi-mid.exe", "FurrVI-High.exe");
        let p = parse(&text, &[]).unwrap().profiles;
        assert_eq!((p[0].source_name.as_str(), p[0].name.as_str(), p[0].executable.as_str()), ("my tweaks", "FurrVI HIGH - Smooth Motion No Edge Bars", "furrvi-high.exe"));
    }

    #[test]
    fn refuses_other_programs_and_odd_values() {
        // another program's profile is never applied to it, only named
        let other = parse(&MID.replace("furrvi-mid.exe", "cyberpunk2077.exe"), &[]).unwrap();
        assert!(other.profiles.is_empty());
        assert_eq!(other.foreign, ["cyberpunk2077.exe"]);
        // ... unless the player aims it at FurrVI builds
        let aimed = parse(&MID.replace("furrvi-mid.exe", "cyberpunk2077.exe"), &["furrvi-mid.exe".into(), "furrvi-high.exe".into()]).unwrap();
        assert_eq!(aimed.profiles.iter().map(|p| p.executable.as_str()).collect::<Vec<_>>(), ["furrvi-mid.exe", "furrvi-high.exe"]);
        assert_eq!(aimed.profiles[1].settings.len(), 3);
        assert!(aimed.foreign.is_empty());
        assert!(parse(MID, &["notepad.exe".into()]).is_err());
        assert!(parse(&MID.replacen("<SettingValue>0</SettingValue>", "<SettingValue>lots</SettingValue>", 1), &[]).unwrap_err().contains("isn't a number"));
        assert!(parse(&MID.replacen("<ValueType>Dword</ValueType>", "<ValueType>Binary</ValueType>", 1), &[]).unwrap_err().contains("Binary"));
        assert!(parse("<html>hi</html>", &[]).is_err());
        assert!(decode(&vec![b'a'; MAX_BYTES + 1]).is_err());
    }

    /// the player's real exports, where they're on this PC (skipped elsewhere)
    #[test]
    fn reads_the_players_exports() {
        let dir = std::path::Path::new(r"C:\Users\dev\Downloads\GTA\cool_fox-release\strong3");
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "nip")) {
            let v = parse(&decode(&std::fs::read(e.path()).unwrap()).unwrap(), &[]).unwrap();
            println!("{}: foreign {:?} {:?}", e.file_name().to_string_lossy(), v.foreign, v.profiles.iter().map(|p| (&p.executable, p.settings.iter().map(|s| (s.label.clone(), s.value.clone())).collect::<Vec<_>>())).collect::<Vec<_>>());
        }
    }

    #[test]
    fn values_are_escaped_on_the_way_out() {
        let text = MID.replacen(
            "<SettingValue>0</SettingValue>\n        <ValueType>Dword</ValueType>",
            "<SettingValue>a &lt;b&gt; &amp; c</SettingValue>\n        <ValueType>String</ValueType>",
            1,
        );
        let p = parse(&text, &[]).unwrap().profiles;
        assert_eq!(p[0].settings[0].value, "a <b> & c");
        let out = decode(&render(&p)).unwrap();
        assert!(out.contains("a &lt;b&gt; &amp; c") && !out.contains("<b>"));
    }
}
