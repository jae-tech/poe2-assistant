//! The item filter that sale value follows. The app keeps its own copy of the
//! file the player chose, so it does not notice when the game's changes.

use domain::Item;
use loot_filter::{Filter, FilterVerdict};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

const FILE: &str = "item.filter";
/// The first line of the copy, followed by the name of the player's file.
const NAME: &str = "# POE2 Companion: ";

/// Without a folder nothing is kept and NeverSink's filter is used.
#[derive(Default)]
pub struct Filters {
    file: Option<PathBuf>,
    own: Mutex<Option<Arc<Filter>>>,
}

impl Filters {
    /// `folder` is the app's data folder.
    pub fn new(folder: &Path) -> Self {
        let file = folder.join(FILE);
        let own = std::fs::read_to_string(&file).ok().and_then(|text| {
            let name = text.lines().next()?.strip_prefix(NAME)?;
            Filter::read(name, &text).ok()
        });
        Self {
            file: Some(file),
            own: Mutex::new(own.map(Arc::new)),
        }
    }

    /// The player's filter, if one was chosen.
    pub fn own(&self) -> Option<Arc<Filter>> {
        self.own.lock().unwrap().clone()
    }

    pub fn judge(&self, item: &Item, base: Option<&str>) -> Option<FilterVerdict> {
        match self.own() {
            Some(own) => own.judge(item, base),
            None => Filter::neversink().judge(item, base),
        }
    }

    /// `name` is the name of the file the player picked.
    pub fn choose(&self, name: &str, data: &str) -> Result<(), String> {
        let name = name.strip_suffix(".filter").unwrap_or(name);
        // It ends up in a line of its own.
        let name = name.replace(char::is_control, " ");
        let filter = Filter::read(name.trim(), data).map_err(|e| e.to_string())?;
        if let Some(file) = &self.file {
            // Written beside it first, so a full disk keeps the old one.
            let new = file.with_extension("new");
            let data = data.trim_start_matches('\u{feff}');
            std::fs::write(&new, format!("{NAME}{}\n{data}", filter.name()))
                .and_then(|()| std::fs::rename(&new, file))
                .map_err(|e| format!("필터를 저장하지 못했습니다. ({e})"))?;
        }
        *self.own.lock().unwrap() = Some(Arc::new(filter));
        Ok(())
    }

    /// Back to NeverSink's.
    pub fn reset(&self) -> Result<(), String> {
        if let Some(file) = &self.file {
            match std::fs::remove_file(file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                    return Err(format!("필터를 삭제하지 못했습니다. ({e})"));
                }
                _ => {}
            }
        }
        *self.own.lock().unwrap() = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chosen_filter_is_kept_until_it_is_removed() {
        let folder = std::env::temp_dir().join(format!("filter-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let name = || Filters::new(&folder).own().map(|f| f.name().to_owned());
        let filters = Filters::new(&folder);
        assert_eq!(name(), None);

        filters
            .choose("내 필터.filter", "\u{feff}Show\r\n\tRarity Rare")
            .unwrap();
        assert_eq!(name().as_deref(), Some("내 필터"));
        // What cannot be read leaves the old one.
        assert!(filters.choose("x.json", "{}").is_err());
        assert_eq!(name().as_deref(), Some("내 필터"));

        filters.reset().unwrap();
        filters.reset().unwrap();
        assert_eq!(name(), None);
        assert!(filters.own().is_none());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
