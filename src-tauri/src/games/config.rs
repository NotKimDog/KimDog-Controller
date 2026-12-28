use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub(crate) const CONTENT_MANAGER_NAME: &str = "Assetto Corsa(CM)";
/// Content Manager launches this game, so both go by its name.
pub(crate) const ASSETTO_CORSA: &str = "Assetto Corsa";
const FILE_NAME: &str = "GameConfigInfo.xml";
const DEFAULT_CONFIG: &str = include_str!("../../resources/GameConfigInfo.xml");

#[derive(Deserialize)]
#[serde(rename = "Game_Config")]
struct GameConfig {
    #[serde(rename = "Game", default)]
    games: Vec<Game>,
}

#[derive(Deserialize, Serialize)]
pub struct Game {
    pub name: String,
    pub rank: u32,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub program: String,
}

#[derive(Serialize)]
pub struct GameConfigView {
    path: PathBuf,
    pub games: Vec<Game>,
}

fn parse(xml: &str) -> Result<GameConfig, String> {
    quick_xml::de::from_str(xml)
        .map_err(|error| format!("Could not read game configuration: {error}"))
}

fn default_program(name: &str) -> Option<&'static str> {
    match name {
        "American Truck Simulator" => Some("amtrucks.exe"),
        "Euro Truck Simulator 2" => Some("eurotrucks2.exe"),
        CONTENT_MANAGER_NAME => Some("Content Manager.exe"),
        _ => None,
    }
}

fn seed_programs(xml: &str) -> String {
    xml.split_inclusive("</Game>")
        .map(|block| {
            for name in [
                "American Truck Simulator",
                "Euro Truck Simulator 2",
                CONTENT_MANAGER_NAME,
            ] {
                if block.contains(&format!("<name>{name}</name>")) {
                    let program = default_program(name).unwrap();
                    let value = format!("<program>{program}</program>");
                    return block
                        .replace("<program></program>", &value)
                        .replace("<program/>", &value)
                        .replace("<program />", &value);
                }
            }
            block.to_owned()
        })
        .collect()
}

pub fn ensure(documents: &Path) -> Result<PathBuf, String> {
    let folder = documents.join("KimDog Controller");
    let destination = folder.join(FILE_NAME);
    if destination
        .try_exists()
        .map_err(|error| error.to_string())?
    {
        return Ok(destination);
    }

    let source = documents.join("MOZA Pit House").join(FILE_NAME);
    let xml = match fs::read_to_string(source) {
        Ok(xml) => xml,
        Err(error) if error.kind() == io::ErrorKind::NotFound => DEFAULT_CONFIG.to_owned(),
        Err(error) => {
            return Err(format!(
                "Could not open the Pit House game configuration: {error}"
            ))
        }
    };
    let config = parse(&xml)?;
    let mut xml = seed_programs(&xml);
    if !config
        .games
        .iter()
        .any(|game| game.name.eq_ignore_ascii_case(CONTENT_MANAGER_NAME))
    {
        let rank = config
            .games
            .iter()
            .map(|game| game.rank)
            .max()
            .map_or(0, |rank| rank.saturating_add(1));
        let closing = xml
            .rfind("</Game_Config>")
            .ok_or("Game_Config closing element is missing.")?;
        xml.insert_str(closing, &format!(
            "    <Game>\n        <name>{CONTENT_MANAGER_NAME}</name>\n        <rank>{rank}</rank>\n        <path></path>\n        <program>Content Manager.exe</program>\n    </Game>\n"
        ));
    }

    fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let mut file = match OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&destination)
    {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => return Ok(destination),
        Err(error) => return Err(error.to_string()),
    };
    if let Err(error) = file
        .write_all(xml.as_bytes())
        .and_then(|()| file.sync_all())
    {
        drop(file);
        let _ = fs::remove_file(&destination);
        return Err(format!(
            "Could not create the KimDog Controller game configuration: {error}"
        ));
    }
    Ok(destination)
}

/// A name without case, spaces or marks such as ®, to tell whether two match.
fn loose(name: &str) -> String {
    name.chars()
        .filter(|letter| letter.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Adds the games in a newer list that the user's own does not have. Nothing
/// already there is changed, so chosen paths are kept.
pub fn add_games(documents: &Path, newer: &str) -> Result<usize, String> {
    let newer = parse(newer)?.games;
    let destination = ensure(documents)?;
    let mut xml = fs::read_to_string(&destination).map_err(|error| error.to_string())?;
    let current = parse(&xml)?.games;
    let mut known: std::collections::HashSet<String> =
        current.iter().map(|game| loose(&game.name)).collect();
    let mut rank = current.iter().map(|game| game.rank).max().unwrap_or(0);
    let mut added = String::new();
    let mut count = 0;
    for game in newer {
        let name = game.name.trim();
        // A program is a file name only, never a path to somewhere.
        let program = game.program.trim();
        if name.is_empty()
            || name.len() > 100
            || program.len() > 100
            || program.contains(['/', '\\', ':'])
            || !known.insert(loose(name))
        {
            continue;
        }
        rank = rank.saturating_add(1);
        count += 1;
        added.push_str(&format!(
            "    <Game>\n        <name>{}</name>\n        <rank>{rank}</rank>\n        <path></path>\n        <program>{}</program>\n    </Game>\n",
            quick_xml::escape::escape(name),
            quick_xml::escape::escape(program),
        ));
    }
    if count > 0 {
        let closing = xml
            .rfind("</Game_Config>")
            .ok_or("Game_Config closing element is missing.")?;
        xml.insert_str(closing, &added);
        crate::presets::atomic_save(&destination, xml.as_bytes())
            .map_err(|error| error.to_string())?;
    }
    Ok(count)
}

pub fn read(documents: &Path) -> Result<GameConfigView, String> {
    let path = ensure(documents)?;
    let xml = fs::read_to_string(&path).map_err(|error| {
        format!("Could not open the KimDog Controller game configuration: {error}")
    })?;
    let mut games = parse(&xml)?.games;
    for game in &mut games {
        if game.program.trim().is_empty() {
            if let Some(program) = default_program(&game.name) {
                game.program = program.to_owned();
            }
        }
    }
    games.sort_by_key(|game| game.rank);
    Ok(GameConfigView { path, games })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_pit_house_config_only_when_kimdog_copy_is_missing() {
        let documents = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let pit_house = documents.join("MOZA Pit House");
        fs::create_dir_all(&pit_house).unwrap();
        let config = r#"<Game_Config><Game><name>Test game</name><rank>7</rank><path>D:\Games</path><program>game.exe</program></Game></Game_Config>"#;
        fs::write(pit_house.join(FILE_NAME), config).unwrap();

        let imported = read(&documents).unwrap();
        assert!(fs::read_to_string(&imported.path)
            .unwrap()
            .contains("<program>game.exe</program>"));
        assert_eq!(imported.games[0].program, "game.exe");

        fs::write(&imported.path, config.replace("game.exe", "custom.exe")).unwrap();
        assert_eq!(read(&documents).unwrap().games[0].program, "custom.exe");

        fs::remove_dir_all(documents).unwrap();
    }

    #[test]
    fn a_newer_list_only_adds_what_is_missing() {
        let documents = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let before = read(&documents).unwrap().games.len();
        let newer = r#"<Game_Config><Game><name>Assetto-Corsa®</name><rank>0</rank><program>other.exe</program></Game><Game><name>Brand New &amp; Shiny</name><rank>0</rank><program>new.exe</program></Game><Game><name>Sneaky</name><rank>0</rank><program>..\evil.exe</program></Game></Game_Config>"#;
        assert_eq!(add_games(&documents, newer).unwrap(), 1);
        assert_eq!(add_games(&documents, newer).unwrap(), 0);
        let after = read(&documents).unwrap().games;
        assert_eq!(after.len(), before + 1);
        assert_eq!(after.last().unwrap().name, "Brand New & Shiny");
        assert!(after.iter().all(|game| game.program != "other.exe"));
        fs::remove_dir_all(documents).unwrap();
    }

    #[test]
    fn creates_bundled_config_without_pit_house() {
        let documents = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let view = read(&documents).unwrap();
        assert!(view
            .games
            .iter()
            .any(|game| game.name == "Farming Simulator 25"));
        assert_eq!(
            view.path,
            documents.join("KimDog Controller").join(FILE_NAME)
        );
        let xml = fs::read_to_string(view.path).unwrap();
        assert!(xml.contains("<program>amtrucks.exe</program>"));
        assert!(xml.contains("<program>eurotrucks2.exe</program>"));
        assert!(xml.contains("<name>Assetto Corsa(CM)</name>"));
        assert!(xml.contains("<program>Content Manager.exe</program>"));
        fs::remove_dir_all(documents).unwrap();
    }
}
