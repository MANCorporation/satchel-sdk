//! The camera, picture by picture.
use crate::{call, Result};
use serde_json::json;
use std::fs::File;
use std::io::Read;

pub struct Camera {
    pipe: File,
    size: (u32, u32),
}

#[derive(Debug, Clone)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    /// Red, green, blue; row after row from the top.
    pub rgb: Vec<u8>,
}

/// Asks the user the first time; `None` if they do not allow it. The width has to be
/// divisible by 4, like 640 × 480. The camera is off again when this is dropped.
pub fn open(width: u32, height: u32) -> Result<Option<Camera>> {
    Ok(call(json!({ "call": "camera", "width": width, "height": height }))?.1.map(|pipe| Camera { pipe, size: (width, height) }))
}

/// Waits for the next picture; ends when the camera is gone.
impl Iterator for Camera {
    type Item = Frame;
    fn next(&mut self) -> Option<Frame> {
        let (width, height) = self.size;
        let mut rgb = vec![0; (width * height * 3) as usize];
        self.pipe.read_exact(&mut rgb).ok()?;
        Some(Frame { width, height, rgb })
    }
}
