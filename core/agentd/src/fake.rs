//! A pretend system for tests: canned answers instead of real programs, and a
//! small home folder with a few things to clean up.

use std::fs;
use std::path::Path;
use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use pikko_agent::model::{ChatClient, ModelError, Msg, Reply};
use pikko_agent::tool::ToolError;
use pikko_agent::tools::media::{MediaCmd, MediaControl};
use pikko_agent::undo::{CommandRunner, UndoError};
use serde_json::Value;

pub struct FakeSystem;

impl CommandRunner for FakeSystem {
    fn run(&self, argv: &[&str]) -> Result<String, UndoError> {
        Ok(match argv {
            ["brightnessctl", "-m"] => "fake,backlight,500,50%,1000".to_string(),
            ["wpctl", "get-volume", ..] => "Volume: 0.50".to_string(),
            _ => String::new(),
        })
    }
}

pub fn seed_home(home: &Path) -> std::io::Result<()> {
    let installer = home.join("Downloads/setup.deb");
    fs::create_dir_all(installer.parent().unwrap())?;
    fs::write(&installer, vec![1u8; 4096])?;
    fs::OpenOptions::new()
        .write(true)
        .open(&installer)?
        .set_modified(SystemTime::now() - Duration::from_secs(45 * 86_400))?;
    // Two pdfs for the file search.
    fs::create_dir_all(home.join("Documents/School"))?;
    fs::write(home.join("Documents/report.pdf"), vec![4u8; 1500])?;
    fs::write(home.join("Documents/School/invoice.pdf"), vec![5u8; 700])?;
    fs::create_dir_all(home.join(".cache/thumbnails"))?;
    fs::write(home.join(".cache/thumbnails/a.png"), vec![2u8; 8192])?;
    fs::create_dir_all(home.join(".local/share/Trash/files"))?;
    fs::write(home.join(".local/share/Trash/files/old.iso"), vec![3u8; 2048])?;
    Ok(())
}

/// The canned answer to a `SuggestCommand` for `# find big files`, or `None`
/// for any other request.
fn canned_suggestion(messages: &[Msg]) -> Option<Reply> {
    let is_suggest = messages.first().is_some_and(|m| m.content.starts_with("Suggest one single-line shell command"));
    let asked = messages.last()?.content.trim().trim_start_matches('#').trim().to_lowercase();
    (is_suggest && asked == "find big files").then(|| {
        Reply::Text(
            r#"{"command":"du -ah ~/Downloads | sort -rh | head -n 10","parts":[{"bit":"du -ah ~/Downloads","means":"measure the size of everything in Downloads"},{"bit":"sort -rh","means":"put the biggest first"},{"bit":"head -n 10","means":"keep only the first ten lines"}]}"#
                .into(),
        )
    })
}

/// A pretend cloud that answers every request the same way, in this process.
/// Nothing goes over the network.
pub struct FakeCloud;

#[async_trait]
impl ChatClient for FakeCloud {
    async fn chat(&self, messages: &[Msg], _tools: &[Value]) -> Result<Reply, ModelError> {
        Ok(canned_suggestion(messages).unwrap_or_else(|| Reply::Text("(pretend cloud reply)".into())))
    }
}

/// A pretend model on this device: it only knows the canned suggestion, and
/// is "not running" for everything else, as before.
pub struct FakeLocal;

#[async_trait]
impl ChatClient for FakeLocal {
    async fn chat(&self, messages: &[Msg], _tools: &[Value]) -> Result<Reply, ModelError> {
        canned_suggestion(messages).ok_or(ModelError::Unreachable)
    }
}

/// A pretend music player that always answers. Nothing is played.
pub struct FakeMedia;

#[async_trait]
impl MediaControl for FakeMedia {
    async fn send(&self, cmd: MediaCmd) -> Result<String, ToolError> {
        Ok(cmd.done_message().into())
    }
}
