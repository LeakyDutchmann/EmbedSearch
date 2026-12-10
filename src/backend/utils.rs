use std::path::PathBuf;
use anyhow::anyhow;

pub fn app_dir() -> anyhow::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    let dir = exe.parent()
        .ok_or_else( || anyhow!("Failed to determine app's directory\n")
    )?;  
    Ok(dir.to_path_buf())
}

pub fn app_root() -> anyhow::Result<PathBuf> {
    let exe = std::env::current_exe()?.canonicalize()?;
    let root = if exe.to_string_lossy().contains(".app/Contents/") {
        // inside a bundle: the bundle itself is not writable
        PathBuf::from(std::env::var("HOME")?).join("Library/Application Support/EmbedSearch")
    } else {
        std::env::current_dir()?   // cargo run: same behaviour as today
    };
    std::fs::create_dir_all(root.join("session"))?;
    std::fs::create_dir_all(root.join("data"))?;
    Ok(root)
}

pub fn model_path() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let p = dir.join("../Resources/models/model.onnx");
            if p.exists() {
                return p;
            }
        }
    }
    PathBuf::from("models/model.onnx")
}