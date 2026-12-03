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
    fs::create_dir_all(home.join(".cache/thumbnails"))?;
    fs::write(home.join(".cache/thumbnails/a.png"), vec![2u8; 8192])?;
    fs::create_dir_all(home.join(".local/share/Trash/files"))?;
    fs::write(home.join(".local/share/Trash/files/old.iso"), vec![3u8; 2048])?;
    Ok(())
}

/// A pretend cloud that answers every request the same way, in this process.
/// Nothing goes over the network.
pub struct FakeCloud;

#[async_trait]
impl ChatClient for FakeCloud {
    async fn chat(&self, _messages: &[Msg], _tools: &[Value]) -> Result<Reply, ModelError> {
        Ok(Reply::Text("(pretend cloud reply)".into()))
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

/// A pretend screen-reading model (test builds only). It writes the picture it
/// was given to `dump/last.png`: the only way a screenshot reaches disk.
#[cfg(feature = "test-hooks")]
pub struct FakeVision {
    pub dump: Option<std::path::PathBuf>,
    pub text: String,
    pub delay: Duration,
}

#[cfg(feature = "test-hooks")]
#[async_trait]
impl pikko_agent::computer::VisionModel for FakeVision {
    async fn next_action(
        &self,
        _goal: &str,
        _screenshot_png: &[u8],
        _outline: &str,
        _history: &[String],
    ) -> Result<(String, Value), ModelError> {
        Err(ModelError::BadReply)
    }

    async fn describe(&self, screenshot_png: &[u8], _outline: &str) -> Result<String, ModelError> {
        if let Some(dir) = &self.dump {
            let _ = fs::create_dir_all(dir);
            // Written whole, then moved into place, so a reader never sees half a picture.
            let tmp = dir.join(".last.png.tmp");
            if fs::write(&tmp, screenshot_png).is_ok() {
                let _ = fs::rename(&tmp, dir.join("last.png"));
            }
        }
        if !self.delay.is_zero() {
            tokio::time::sleep(self.delay).await;
        }
        Ok(self.text.clone())
    }
}

/// The pretend model for `do`: the actions of a script file, one per model
/// call, from a JSON array of `{ "tool": ..., "args": {...} }`. Looks are
/// answered by the plain pretend model.
#[cfg(feature = "test-hooks")]
pub struct ScriptedVision {
    pub script: pikko_agent::computer::FakeVisionModel,
    pub looks: FakeVision,
}

#[cfg(feature = "test-hooks")]
impl ScriptedVision {
    /// Reads the script. Errors are words for the person running the test.
    pub fn load(file: &Path, looks: FakeVision) -> Result<Self, String> {
        let text = fs::read_to_string(file).map_err(|e| format!("--fake-vision-script: {e}"))?;
        let steps: Vec<Value> = serde_json::from_str(&text).map_err(|e| format!("--fake-vision-script: {e}"))?;
        let script = pikko_agent::computer::FakeVisionModel::new();
        for step in steps {
            let tool = step
                .get("tool")
                .and_then(Value::as_str)
                .ok_or_else(|| "--fake-vision-script: every step needs a \"tool\"".to_string())?;
            let args = step.get("args").cloned().filter(|a| !a.is_null()).unwrap_or_else(|| serde_json::json!({}));
            script.push(tool, args);
        }
        Ok(Self { script, looks })
    }
}

#[cfg(feature = "test-hooks")]
#[async_trait]
impl pikko_agent::computer::VisionModel for ScriptedVision {
    async fn next_action(
        &self,
        goal: &str,
        screenshot_png: &[u8],
        outline: &str,
        history: &[String],
    ) -> Result<(String, Value), ModelError> {
        self.script.next_action(goal, screenshot_png, outline, history).await
    }

    async fn describe(&self, screenshot_png: &[u8], outline: &str) -> Result<String, ModelError> {
        self.looks.describe(screenshot_png, outline).await
    }
}

/// The pretend model as the cloud model; the "This device only" switch is the real one.
#[cfg(feature = "test-hooks")]
pub struct FakeVisionSource {
    pub handle: pikko_agent::model::VisionHandle,
    pub model: std::sync::Arc<dyn pikko_agent::computer::VisionModel>,
}

#[cfg(feature = "test-hooks")]
#[async_trait]
impl pikko_agent::computer::service::VisionSource for FakeVisionSource {
    fn device_only(&self) -> bool {
        self.handle.is_device_only()
    }
    async fn cloud_route(&self) -> Result<pikko_agent::model::VisionRoute, pikko_agent::model::VisionSetupError> {
        Ok(pikko_agent::model::VisionRoute {
            model: self.model.clone(),
            budget: std::sync::Arc::new(pikko_agent::computer::NoBudget),
            used: pikko_agent::model::Used::Cloud,
        })
    }
}
