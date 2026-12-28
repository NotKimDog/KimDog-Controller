//! Device pictures from the user's own MOZA Pit House installation.
//!
//! Pit House V1 keeps a catalogue of its hardware in a Qt resource bundle. It
//! is read while KimDog runs; none of MOZA's artwork ships with KimDog.

use base64::Engine;
use std::{collections::HashMap, io::Read, path::PathBuf, sync::OnceLock};

const BUNDLE: &str = r"MOZA Pit House\bin\general.product_infos.rcc";
/// The large artwork Pit House draws its device pages with.
const ARTWORK: &str = r"MOZA Pit House\bin\resource.rcc";

struct Catalogue {
    entries: Vec<Entry>,
    files: HashMap<String, Vec<u8>>,
}

#[derive(serde::Deserialize)]
struct Entry {
    #[serde(rename = "imageFileName")]
    image: String,
    #[serde(rename = "productCategory")]
    category: String,
    #[serde(rename = "productTypeRegexPattern")]
    identity: String,
    names: HashMap<String, String>,
}

fn number(data: &[u8], at: usize, width: usize) -> Option<usize> {
    let bytes = data.get(at..at.checked_add(width)?)?;
    Some(
        bytes
            .iter()
            .fold(0, |total, &byte| total << 8 | usize::from(byte)),
    )
}

/// Every file in a Qt `.rcc` bundle, by name.
fn unpack(data: &[u8]) -> Option<HashMap<String, Vec<u8>>> {
    unpack_where(data, |_| true)
}

/// Only the wanted files, so a large bundle is not unpacked whole.
fn unpack_where(data: &[u8], wanted: impl Fn(&str) -> bool) -> Option<HashMap<String, Vec<u8>>> {
    if data.get(..4)? != b"qres" {
        return None;
    }
    let version = number(data, 4, 4)?;
    let (tree, blobs, names) = (
        number(data, 8, 4)?,
        number(data, 12, 4)?,
        number(data, 16, 4)?,
    );
    let size = if version >= 2 { 22 } else { 14 };
    let mut files = HashMap::new();
    let mut pending = vec![0];
    let mut visited = 0;
    while let Some(index) = pending.pop() {
        visited += 1;
        if visited > 10_000 {
            return None;
        }
        let node = tree + index * size;
        let flags = number(data, node + 4, 2)?;
        if flags & 2 != 0 {
            let count = number(data, node + 6, 4)?;
            let first = number(data, node + 10, 4)?;
            if count > 10_000 {
                return None;
            }
            pending.extend(first..first + count);
            continue;
        }
        let start = names + number(data, node, 4)?;
        let length = number(data, start, 2)?;
        let name: Vec<u16> = data
            .get(start + 6..start + 6 + length * 2)?
            .chunks_exact(2)
            .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
            .collect();
        let name = String::from_utf16_lossy(&name);
        if !wanted(&name) {
            continue;
        }
        let at = blobs + number(data, node + 10, 4)?;
        let body = data.get(at + 4..at + 4 + number(data, at, 4)?)?;
        let body = match flags {
            // Zlib data follows its unpacked size.
            flag if flag & 1 != 0 => {
                let mut out = Vec::new();
                flate2::read::ZlibDecoder::new(body.get(4..)?)
                    .take(4 << 20)
                    .read_to_end(&mut out)
                    .ok()?;
                out
            }
            flag if flag & 4 != 0 => continue,
            _ => body.to_vec(),
        };
        files.insert(name, body);
    }
    Some(files)
}

fn bundle_path(bundle: &str) -> Option<PathBuf> {
    ["ProgramFiles(x86)", "ProgramFiles"]
        .iter()
        .filter_map(std::env::var_os)
        .map(|folder| PathBuf::from(folder).join(bundle))
        .find(|path| path.is_file())
}

fn catalogue() -> Option<&'static Catalogue> {
    static CATALOGUE: OnceLock<Option<Catalogue>> = OnceLock::new();
    CATALOGUE
        .get_or_init(|| {
            let files = unpack(&std::fs::read(bundle_path(BUNDLE)?).ok()?)?;
            // The file starts with a byte order mark.
            let text = std::str::from_utf8(files.get("config.json")?).ok()?;
            let entries = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
            Some(Catalogue { entries, files })
        })
        .as_ref()
}

/// Lower case letters and digits, without the maker or a plural "s".
fn key(name: &str) -> String {
    let name = name.strip_prefix("MOZA ").unwrap_or(name);
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .collect::<String>()
        .to_ascii_lowercase()
        .trim_end_matches('s')
        .to_owned()
}

fn find<'a>(entries: &'a [Entry], name: &str) -> Option<&'a Entry> {
    // A wheel is listed as "MOZA <identity> Wheel" and matched on its identity.
    if let Some(identity) = name
        .strip_prefix("MOZA ")
        .and_then(|rest| rest.strip_suffix(" Wheel"))
    {
        // The catalogue knows a CS V2 by its hardware code, or as "CS V2.1".
        let identity = if identity == "CS V2" {
            "CS V2.1"
        } else {
            identity
        };
        return entries.iter().find(|entry| {
            entry.category == "Steering Wheel"
                && entry.identity != ".*"
                && regex::Regex::new(&entry.identity)
                    .is_ok_and(|pattern| pattern.is_match(identity))
        });
    }
    entries.iter().find(|entry| {
        entry
            .names
            .get("en_US")
            .is_some_and(|known| key(known) == key(name))
    })
}

fn data_url(image: &[u8]) -> String {
    let encoded = base64::engine::general_purpose::STANDARD.encode(image);
    format!("data:image/png;base64,{encoded}")
}

/// A device page's large picture, and for a wheel Pit House's button numbers.
#[derive(serde::Serialize)]
pub struct Art {
    picture: String,
    numbers: Option<String>,
}

/// The file names of the large picture and the button numbers for a device.
fn art_files(entry: &Entry) -> Option<(String, Option<String>)> {
    let code = entry.image.strip_prefix("img_")?.split('@').next()?;
    let code = code.to_ascii_lowercase().replace("_v30", "v2");
    Some(if entry.category == "Steering Wheel" {
        // Some wheels are filed under another name than the catalogue uses.
        let (picture, numbers) = match code.as_str() {
            "frs" => ("fs", "fsr"),
            "w00" => ("rs_v2", "rsv2"),
            "rs_alcantara_o" => ("rs_alcantara", "rso"),
            "rs_nappa_o" => ("rs_nappa", "rso"),
            "rs_alcantara_d" => ("rs_alcantara_d", "rso"),
            "rs_nappa_d" => ("rs_nappa_d", "rso"),
            "w16" => ("esx", "esx"),
            "d05" | "d06_xbox" => ("es", "es"),
            same => (same, same),
        };
        (
            format!("img_{picture}_wheel.png"),
            Some(format!("img_{numbers}_buttonid.png")),
        )
    } else {
        (format!("img_{code}.png"), None)
    })
}

pub fn art(name: &str) -> Option<Art> {
    let (picture, numbers) = art_files(find(&catalogue()?.entries, name)?)?;
    let data = std::fs::read(bundle_path(ARTWORK)?).ok()?;
    let mut files: HashMap<String, Vec<u8>> = unpack_where(&data, |file| {
        let file = file.to_ascii_lowercase();
        file == picture || Some(&file) == numbers.as_ref()
    })?
    .into_iter()
    .map(|(file, body)| (file.to_ascii_lowercase(), body))
    .collect();
    Some(Art {
        picture: data_url(&files.remove(&picture)?),
        numbers: numbers
            .and_then(|file| files.remove(&file))
            .map(|image| data_url(&image)),
    })
}

/// A much larger picture of the very same shot, where Pit House has one. Each
/// pair was compared by eye: other large files are drawings, have blank screens
/// or show a different model.
fn sharp_file(image: &str) -> Option<&'static str> {
    let code = image.strip_prefix("img_")?.split('@').next()?;
    Some(match code.to_ascii_lowercase().as_str() {
        "d11_r21" => "img_d11_r21@2x.png",
        "r16_wheel_base" => "img_r16_orange@3x.png",
        "r16_black_wheel_base" => "img_r16_black@3x.png",
        "r21_wheel_base" => "img_r21_black@3x.png",
        "r9_wheel_base" => "img_r9_black@3x.png",
        "r9white_wheel_base" => "img_r9_white@3x.png",
        "d05_wheel_base" => "img_r5_black@3x.png",
        "r3_wheel_base" => "img_r3_black.png",
        "r12_wheel_base" => "img_r12_black.png",
        "d12_r16" => "img_r16_ultra.png",
        "d12_r16s" => "img_r16s_ultra.png",
        "d13_r5s" => "img_r5s_pro.png",
        "d14" => "img_r12_pro.png",
        "d01_pedal" => "img_pedal_d01@3x.png",
        "pedal" => "img_pedal@3x.png",
        "p02_pedal" => "img_pedal_p02@3x.png",
        "d05_pedal" => "img_pedal_d05@3x.png",
        "p01_pedal_v2" => "p01v2_new01.png",
        "hbp" => "img_handbrake_min.png",
        "hgp" => "img_h_shifter_min.png",
        "sgp" => "img_s_shifter_min.png",
        "e_stop" => "img_e-stop.png",
        "hub" => "img_hub.png",
        "s07" => "img_s07.png",
        "m00" => "img_m00_wheel.png",
        "j00" => "s14_right_rod_mh16.png",
        "j01" => "s14_right_rod_ma3x.png",
        "j03" => "s14_right_rod_mhg.png",
        "rs_alcantara_d" => "img_rs_alcantara_d_wheel@3x.png",
        "rs_nappa_d" => "img_rs_nappa_d_wheel@3x.png",
        "w00" => "img_rs_v2_wheel.png",
        "w01" => "img_w01_wheel.png",
        "cs" => "img_cs_wheel@3x.png",
        "gs" => "img_gs_wheel@3x.png",
        "frs" => "img_fs_wheel@3x.png",
        "d05" => "img_es_wheel@3x.png",
        "d06_xbox" => "img_es_xbox.png",
        "w04_v30" => "img_w04v2_wheel.png",
        "w10" => "img_w10_wheel.png",
        "w14" => "img_w14_wheel.png",
        _ => return None,
    })
}

/// A card picture, and the larger one the app redraws it from.
#[derive(serde::Serialize)]
pub struct Picture {
    picture: String,
    sharp: Option<String>,
}

/// The pictures for each name Pit House recognises.
pub fn pictures(names: &[String]) -> HashMap<String, Picture> {
    let Some(catalogue) = catalogue() else {
        return HashMap::new();
    };
    let found: Vec<(&String, &Entry)> = names
        .iter()
        .filter_map(|name| Some((name, find(&catalogue.entries, name)?)))
        .collect();
    let wanted: Vec<&str> = found
        .iter()
        .filter_map(|(_, entry)| sharp_file(&entry.image))
        .collect();
    // Unpacked once for the whole page, and only the files asked for.
    let large: HashMap<String, Vec<u8>> = bundle_path(ARTWORK)
        .filter(|_| !wanted.is_empty())
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|data| {
            unpack_where(&data, |file| {
                wanted.iter().any(|name| file.eq_ignore_ascii_case(name))
            })
        })
        .unwrap_or_default()
        .into_iter()
        .map(|(file, body)| (file.to_ascii_lowercase(), body))
        .collect();
    found
        .into_iter()
        .filter_map(|(name, entry)| {
            let image = catalogue.files.get(&format!("{}.png", entry.image))?;
            let sharp = sharp_file(&entry.image)
                .and_then(|file| large.get(file))
                .map(|body| data_url(body));
            Some((
                name.clone(),
                Picture {
                    picture: data_url(image),
                    sharp,
                },
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_names_match_catalogue_names() {
        assert_eq!(
            key("MOZA Multi-function Stalks"),
            key("Multi-function Stalk")
        );
        assert_eq!(key("MOZA R12 Base"), key("R12 Base"));
        assert_ne!(key("MOZA R12 Base"), key("R12 Pro Base"));
    }

    #[test]
    fn rejects_files_that_are_not_bundles() {
        assert!(unpack(b"not a bundle").is_none());
        assert!(unpack(b"qres\0\0\0\x03").is_none());
    }

    /// Needs Pit House V1 installed.
    #[test]
    #[ignore = "reads the installed Pit House"]
    fn finds_the_large_artwork() {
        let wheel = art("MOZA TSW Wheel").expect("TSW art");
        assert!(wheel.numbers.is_some());
        assert!(art("MOZA Multi-function Stalks").is_some());
    }

    /// Needs Pit House V1 installed.
    #[test]
    #[ignore = "reads the installed Pit House"]
    fn finds_pictures_in_the_installed_catalogue() {
        let names = [
            "MOZA R12 Base",
            "MOZA TSW Wheel",
            "MOZA CRP Pedals",
            "MOZA Multi-function Stalks",
        ]
        .map(String::from);
        let found = pictures(&names);
        for name in &names {
            println!(
                "{name}: {:?}",
                found
                    .get(name)
                    .map(|found| (found.picture.len(), found.sharp.as_ref().map(String::len)))
            );
        }
        assert_eq!(found.len(), names.len());
    }

    /// Needs Pit House V1 installed.
    #[test]
    #[ignore = "reads the installed Pit House"]
    fn finds_the_sharp_pictures() {
        let names = ["MOZA R12 Base", "MOZA CRP Pedals", "MOZA HBP Handbrake"].map(String::from);
        let found = pictures(&names);
        assert!(names.iter().all(|name| found[name].sharp.is_some()));
    }
}
