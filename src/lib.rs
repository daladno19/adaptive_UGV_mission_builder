//! P1 mission-list model, with optional local SQLite persistence.

mod storage;
use storage::MissionStorage;
use std::path::Path;

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MissionStep {
    GoTo(String),
    Wait(u32),
    ReturnHome,
}

impl fmt::Display for MissionStep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::GoTo(point) => write!(f, "GO_TO {point}"),
            Self::Wait(seconds) => write!(f, "WAIT {seconds}"),
            Self::ReturnHome => write!(f, "RETURN_HOME"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: u64,
    pub step: MissionStep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operator {
    Add,
    Delete,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operand {
    Step(MissionStep),
    Id(u64),
}

/// One triad: (operator, operand1, operand2).
/// P1 operations need only operand1; operand2 is None (null).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Triad {
    pub operator: Operator,
    pub operand1: Operand,
    pub operand2: Option<Operand>,
}

impl Triad {
    fn add(step: MissionStep) -> Self {
        Self { operator: Operator::Add, operand1: Operand::Step(step), operand2: None }
    }
    fn delete(id: u64) -> Self {
        Self { operator: Operator::Delete, operand1: Operand::Id(id), operand2: None }
    }
}

impl fmt::Display for Triad {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (&self.operator, &self.operand1) {
            (Operator::Add, Operand::Step(step)) => write!(f, "ADD {step}"),
            (Operator::Delete, Operand::Id(id)) => write!(f, "DELETE {id}"),
            _ => write!(f, "Nederīga triāde"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    List,
    Change(Triad),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandError {
    pub message: String,
    pub example: &'static str,
}

impl CommandError {
    fn new(message: impl Into<String>, example: &'static str) -> Self {
        Self { message: message.into(), example }
    }
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}. Piemērs: {}", self.message, self.example)
    }
}

/// Parse and validate syntax before constructing an operation.
/// Command keywords are case-insensitive; waypoint identifiers retain case.
pub fn parse(input: &str) -> Result<Command, CommandError> {
    let words: Vec<&str> = input.split_whitespace().collect();
    let Some(command) = words.first() else {
        return Err(CommandError::new("Ievadiet komandu", "ADD WAIT 10"));
    };
    match command.to_ascii_uppercase().as_str() {
        "LIST" => {
            if words.len() != 1 {
                return Err(CommandError::new("LIST nav nepieciešami parametri", "LIST"));
            }
            Ok(Command::List)
        }
        "DELETE" => {
            if words.len() != 2 {
                return Err(CommandError::new("Norādiet vienu ieraksta numuru", "DELETE 2"));
            }
            let id = words[1].parse::<u64>().ok().filter(|n| *n > 0)
                .ok_or_else(|| CommandError::new("Ieraksta numuram jābūt pozitīvam veselam skaitlim", "DELETE 2"))?;
            Ok(Command::Change(Triad::delete(id)))
        }
        "ADD" => {
            let Some(kind) = words.get(1) else {
                return Err(CommandError::new("Norādiet misijas darbības veidu", "ADD GO_TO WP1"));
            };
            let step = match kind.to_ascii_uppercase().as_str() {
                "GO_TO" => {
                    if words.len() != 3 || !valid_point(words[2]) {
                        return Err(CommandError::new("Norādiet vienu punkta identifikatoru (1–32 burti, cipari, '_' vai '-')", "ADD GO_TO WP1"));
                    }
                    MissionStep::GoTo(words[2].to_owned())
                }
                "WAIT" => {
                    if words.len() != 3 {
                        return Err(CommandError::new("Norādiet gaidīšanas ilgumu sekundēs", "ADD WAIT 10"));
                    }
                    let seconds = words[2].parse::<u32>().ok().filter(|n| (1..=3600).contains(n))
                        .ok_or_else(|| CommandError::new("Ilgumam jābūt veselam skaitlim no 1 līdz 3600", "ADD WAIT 10"))?;
                    MissionStep::Wait(seconds)
                }
                "RETURN_HOME" => {
                    if words.len() != 2 {
                        return Err(CommandError::new("RETURN_HOME nav nepieciešami parametri", "ADD RETURN_HOME"));
                    }
                    MissionStep::ReturnHome
                }
                _ => return Err(CommandError::new("Nezināms misijas darbības veids", "ADD GO_TO WP1 / ADD WAIT 10 / ADD RETURN_HOME")),
            };
            Ok(Command::Change(Triad::add(step)))
        }
        _ => Err(CommandError::new("Nezināma komanda", "ADD WAIT 10 / LIST / DELETE 2")),
    }
}

fn valid_point(point: &str) -> bool {
    !point.is_empty() && point.len() <= 32 && point.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum UndoData {
    Added { id: u64 },
    Deleted { entry: Entry, index: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct HistoryEntry {
    triad: Triad,
    undo: UndoData,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroReport {
    pub completed: usize,
    pub total: usize,
    pub error: Option<CommandError>,
}

/// Mission entries and the next ID can persist in SQLite. Undo and macro state are session-local.
pub struct MissionModel {
    entries: Vec<Entry>,
    history: Vec<HistoryEntry>,
    saved_macro: Vec<Triad>,
    recording: bool,
    next_id: u64,
    storage: Option<MissionStorage>,
}

impl Default for MissionModel {
    fn default() -> Self {
        Self { entries: Vec::new(), history: Vec::new(), saved_macro: Vec::new(), recording: false, next_id: 1, storage: None }
    }
}

impl MissionModel {
    /// Open or create a persistent mission. No silent fallback on load failure.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, Box<dyn std::error::Error>> {
        let storage = MissionStorage::open(path.as_ref())?;
        let (entries, next_id) = storage.load()?;
        Ok(Self { entries, next_id, storage: Some(storage), ..Self::default() })
    }

    /// Publish the new in-memory state only after the database commits.
    fn commit_entries(&mut self, entries: Vec<Entry>, next_id: u64) -> Result<(), CommandError> {
        if let Some(storage) = &mut self.storage {
            storage.save(&entries, next_id).map_err(|err| CommandError::new(
                format!("Neizdevās saglabāt datus SQLite datubāzē: {err}"), "LIST",
            ))?;
        }
        self.entries = entries;
        self.next_id = next_id;
        Ok(())
    }

    pub fn entries(&self) -> &[Entry] { &self.entries }
    pub fn macro_steps(&self) -> &[Triad] { &self.saved_macro }
    pub fn recording(&self) -> bool { self.recording }
    pub fn history_len(&self) -> usize { self.history.len() }
    pub fn can_undo(&self) -> bool { !self.recording && !self.history.is_empty() }
    pub fn can_play(&self) -> bool { !self.recording && !self.saved_macro.is_empty() }

    pub fn history_lines(&self) -> impl Iterator<Item = String> + '_ {
        self.history.iter().rev().map(|h| match &h.undo {
            UndoData::Added { id } => format!("{} → #{id}", h.triad),
            UndoData::Deleted { .. } => h.triad.to_string(),
        })
    }

    pub fn list_text(&self) -> String {
        if self.entries.is_empty() {
            "Misijas saraksts ir tukšs.".to_owned()
        } else {
            self.entries.iter().map(|e| format!("#{}  {}", e.id, e.step)).collect::<Vec<_>>().join("\n")
        }
    }

    pub fn execute_text(&mut self, input: &str) -> Result<String, CommandError> {
        match parse(input)? {
            Command::List => Ok(self.list_text()),
            Command::Change(triad) => self.apply(&triad),
        }
    }

    /// Common execution function for both text commands and macro playback.
    /// A failed operation does not change the list, IDs, history or macro.
    fn apply(&mut self, triad: &Triad) -> Result<String, CommandError> {
        let mut entries = self.entries.clone();
        let mut next_id = self.next_id;
        let (undo, message) = match (&triad.operator, &triad.operand1, &triad.operand2) {
            (Operator::Add, Operand::Step(step), None) => {
                let id = self.next_id;
                let next = id.checked_add(1).ok_or_else(|| CommandError::new("Ierakstu numuru limits sasniegts", "LIST"))?;
                entries.push(Entry { id, step: step.clone() });
                next_id = next;
                (UndoData::Added { id }, format!("Pievienots #{id}: {step}"))
            }
            (Operator::Delete, Operand::Id(id), None) => {
                let index = self.entries.iter().position(|e| e.id == *id)
                    .ok_or_else(|| CommandError::new(format!("Ieraksts #{id} neeksistē"), "LIST"))?;
                let entry = entries.remove(index);
                (UndoData::Deleted { entry, index }, format!("Dzēsts ieraksts #{id}."))
            }
            _ => return Err(CommandError::new("Nederīga darbības triāde", "ADD WAIT 10")),
        };
        self.commit_entries(entries, next_id)?;
        self.history.push(HistoryEntry { triad: triad.clone(), undo });
        if self.recording {
            self.saved_macro.push(triad.clone());
        }
        Ok(message)
    }

    pub fn undo(&mut self) -> Result<Option<String>, CommandError> {
        if !self.can_undo() { return Ok(None); }
        let Some(last) = self.history.last().cloned() else { return Ok(None); };
        let mut entries = self.entries.clone();
        // LIFO history guarantees that the entry/index from the last change is valid.
        let message = match last.undo {
            UndoData::Added { id } => {
                let index = entries.iter().position(|e| e.id == id)
                    .expect("last added entry must exist");
                entries.remove(index);
                format!("Atsaukta pievienošana: #{id}.")
            }
            UndoData::Deleted { entry, index } => {
                let id = entry.id;
                entries.insert(index, entry);
                format!("Atjaunots ieraksts #{id} sākotnējā vietā.")
            }
        };
        self.commit_entries(entries, self.next_id)?;
        self.history.pop();
        Ok(Some(message))
    }

    /// A new recording replaces the previous macro immediately.
    pub fn start_recording(&mut self) -> bool {
        if self.recording { return false; }
        self.saved_macro.clear();
        self.recording = true;
        true
    }

    pub fn stop_recording(&mut self) -> bool {
        if !self.recording { return false; }
        self.recording = false;
        true
    }

    pub fn play_macro(&mut self) -> Option<MacroReport> {
        if !self.can_play() { return None; }
        let steps = self.saved_macro.clone();
        let total = steps.len();
        for (index, triad) in steps.iter().enumerate() {
            if let Err(error) = self.apply(triad) {
                return Some(MacroReport { completed: index, total, error: Some(error) });
            }
        }
        Some(MacroReport { completed: total, total, error: None })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(model: &MissionModel) -> Vec<u64> {
        model.entries().iter().map(|e| e.id).collect()
    }

    #[test]
    fn p1_01_add_entry() {
        let mut m = MissionModel::default();
        assert_eq!(m.execute_text("ADD GO_TO WP1").unwrap(), "Pievienots #1: GO_TO WP1");
        m.execute_text("ADD WAIT 10").unwrap();
        m.execute_text("ADD RETURN_HOME").unwrap();
        assert_eq!(ids(&m), vec![1, 2, 3]);
        assert_eq!(m.history_len(), 3);
    }

    #[test]
    fn p1_02_list_does_not_change_history() {
        let mut m = MissionModel::default();
        assert_eq!(m.execute_text("LIST").unwrap(), "Misijas saraksts ir tukšs.");
        m.execute_text("ADD WAIT 10").unwrap();
        assert_eq!(m.execute_text("list").unwrap(), "#1  WAIT 10");
        assert_eq!(m.history_len(), 1);
    }

    #[test]
    fn p1_03_delete_existing() {
        let mut m = MissionModel::default();
        m.execute_text("ADD WAIT 10").unwrap();
        m.execute_text("DELETE 1").unwrap();
        assert!(m.entries().is_empty());
        assert_eq!(m.history_len(), 2);
    }

    #[test]
    fn p1_04_invalid_text_is_non_mutating() {
        let mut m = MissionModel::default();
        m.execute_text("ADD WAIT 10").unwrap();
        m.start_recording();
        let before = m.entries().to_vec();
        for input in ["", "BOGUS", "ADD", "ADD GO_TO", "ADD GO_TO WP!", "ADD GO_TO A B", "ADD WAIT", "ADD WAIT 0", "ADD WAIT 3601", "ADD WAIT -1", "ADD WAIT 1.5", "ADD RETURN_HOME extra", "DELETE", "DELETE 0", "DELETE x", "DELETE 1 2", "LIST extra"] {
            assert!(m.execute_text(input).is_err(), "accepted: {input}");
            assert_eq!(m.entries(), before.as_slice());
            assert_eq!(m.history_len(), 1);
            assert!(m.macro_steps().is_empty());
        }
        m.execute_text("ADD WAIT 1").unwrap();
        assert_eq!(ids(&m), vec![1, 2]);
    }

    #[test]
    fn p1_05_delete_missing_does_not_change_state() {
        let mut m = MissionModel::default();
        m.execute_text("ADD RETURN_HOME").unwrap();
        m.start_recording();
        let before = m.entries().to_vec();
        assert!(m.execute_text("DELETE 99").is_err());
        assert_eq!(m.entries(), before.as_slice());
        assert_eq!(m.history_len(), 1);
        assert!(m.macro_steps().is_empty());
    }

    #[test]
    fn p1_06_undo_three_changes_restores_ids_and_order() {
        let mut m = MissionModel::default();
        assert!(!m.can_undo());
        m.execute_text("ADD GO_TO WP1").unwrap();
        m.execute_text("ADD WAIT 2").unwrap();
        m.execute_text("ADD RETURN_HOME").unwrap();
        let before = m.entries().to_vec();
        m.execute_text("ADD WAIT 5").unwrap();
        m.execute_text("DELETE 2").unwrap();
        m.execute_text("ADD GO_TO WP2").unwrap();
        for _ in 0..3 { assert!(m.undo().unwrap().is_some()); }
        assert_eq!(m.entries(), before.as_slice());
        m.execute_text("ADD WAIT 1").unwrap();
        assert_eq!(ids(&m), vec![1, 2, 3, 6]);
        for _ in 0..4 { m.undo().unwrap().unwrap(); }
        assert!(!m.can_undo());
        assert!(m.undo().unwrap().is_none());
    }

    #[test]
    fn p1_07_macro_twice_new_ids_and_individual_undo() {
        let mut m = MissionModel::default();
        assert!(!m.can_play());
        m.start_recording();
        m.execute_text("ADD GO_TO WP1").unwrap();
        m.execute_text("LIST").unwrap();
        assert!(m.execute_text("ADD WAIT nope").is_err());
        m.execute_text("ADD WAIT 5").unwrap();
        assert_eq!(m.macro_steps().len(), 2);
        assert!(!m.can_undo());
        assert!(!m.can_play());
        m.stop_recording();
        for _ in 0..2 {
            assert_eq!(m.play_macro().unwrap(), MacroReport { completed: 2, total: 2, error: None });
        }
        assert_eq!(ids(&m), vec![1, 2, 3, 4, 5, 6]);
        assert_eq!(m.history_len(), 6);
        m.undo().unwrap().unwrap();
        assert_eq!(ids(&m), vec![1, 2, 3, 4, 5]);
        m.undo().unwrap().unwrap();
        assert_eq!(ids(&m), vec![1, 2, 3, 4]);
    }

    #[test]
    fn p1_08_macro_stops_on_failure_and_preserves_successful_steps() {
        let mut m = MissionModel::default();
        m.execute_text("ADD GO_TO WP1").unwrap();
        m.start_recording();
        m.execute_text("ADD WAIT 5").unwrap();
        m.execute_text("DELETE 1").unwrap();
        m.execute_text("ADD RETURN_HOME").unwrap();
        m.stop_recording();
        let before = m.entries().to_vec();
        let report = m.play_macro().unwrap();
        assert_eq!((report.completed, report.total), (1, 3));
        assert!(report.error.is_some());
        assert_eq!(ids(&m), vec![2, 3, 4]);
        assert_eq!(m.history_len(), 5);
        m.undo().unwrap().unwrap();
        assert_eq!(m.entries(), before.as_slice());
        assert_eq!(m.macro_steps().len(), 3);
    }

    #[test]
    fn new_recording_replaces_macro_and_empty_macro_is_disabled() {
        let mut m = MissionModel::default();
        m.start_recording();
        m.execute_text("ADD WAIT 5").unwrap();
        m.execute_text("ADD RETURN_HOME").unwrap();
        m.stop_recording();
        assert!(m.can_play());
        m.start_recording();
        assert!(m.macro_steps().is_empty());
        assert!(!m.start_recording());
        m.stop_recording();
        assert!(!m.can_play());
        assert!(m.play_macro().is_none());
    }

    #[test]
    fn macro_delete_uses_current_data_and_undo_restores_original_id() {
        let mut m = MissionModel::default();
        m.execute_text("ADD GO_TO WP1").unwrap();
        m.start_recording();
        m.execute_text("DELETE 1").unwrap();
        m.execute_text("ADD WAIT 3").unwrap();
        m.stop_recording();
        m.undo().unwrap().unwrap();
        m.undo().unwrap().unwrap();
        assert_eq!(ids(&m), vec![1]);
        assert!(m.play_macro().unwrap().error.is_none());
        assert_eq!(ids(&m), vec![3]);
        m.undo().unwrap().unwrap();
        m.undo().unwrap().unwrap();
        assert_eq!(ids(&m), vec![1]);
    }
}
