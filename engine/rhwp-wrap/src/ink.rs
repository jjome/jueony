//! What drawing objects paint, in the wrapper's own types.
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use ::rhwp::renderer::object_ink as engine;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InkSegment {
    Move([f32; 2]),
    Line([f32; 2]),
    Cubic([f32; 6]),
    Close,
}

#[derive(Debug, Clone, PartialEq)]
pub enum InkPaint {
    Solid { color: [u8; 3], opacity: f32 },
    /// A gradient in its own space; `transform` (a b c d e f) takes it to the page. `spread` is
    /// 0 pad, 1 reflect, 2 repeat. Each stop is its offset, colour and opacity.
    Linear { from: [f32; 2], to: [f32; 2], transform: [f32; 6], spread: u8, stops: Vec<(f32, [u8; 3], f32)> },
    Radial { center: [f32; 2], focus: [f32; 2], radius: f32, transform: [f32; 6], spread: u8, stops: Vec<(f32, [u8; 3], f32)> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct InkStroke {
    pub paint: InkPaint,
    pub width: f32,
    /// Lengths of the drawn and skipped pieces in page pixels; empty for a solid line.
    pub dashes: Vec<f32>,
    pub dash_offset: f32,
    /// 0 butt, 1 round, 2 square.
    pub cap: u8,
    /// 0 miter, 1 round, 2 bevel.
    pub join: u8,
    pub miter: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum InkCommand {
    Path { segments: Vec<InkSegment>, even_odd: bool, fill: Option<InkPaint>, stroke: Option<InkStroke> },
    /// A PNG of `width`×`height` units put on the page by `transform` (a b c d e f).
    Image { png: Arc<Vec<u8>>, width: f32, height: f32, transform: [f32; 6], opacity: f32 },
    PushClip { segments: Vec<InkSegment>, even_odd: bool },
    PopClip,
}

/// As many objects as the engine keeps painted.
const KEPT: usize = 256;

type Painted = (Arc<Vec<engine::InkCommand>>, Arc<Vec<InkCommand>>);

/// The engine's shared list as the wrapper's. The same list gives the same shared copy, so the
/// editing view's own shapes for it stay usable.
pub(crate) fn shared(ink: &Arc<Vec<engine::InkCommand>>) -> Arc<Vec<InkCommand>> {
    static COPIES: Mutex<VecDeque<Painted>> = Mutex::new(VecDeque::new());
    let Ok(mut copies) = COPIES.lock() else { return Arc::new(commands(ink)) };
    if let Some(place) = copies.iter().position(|(known, _)| Arc::ptr_eq(known, ink)) {
        if let Some(entry) = copies.remove(place) {
            let copy = entry.1.clone();
            copies.push_back(entry);
            return copy;
        }
    }
    let copy = Arc::new(commands(ink));
    copies.push_back((ink.clone(), copy.clone()));
    if copies.len() > KEPT {
        copies.pop_front();
    }
    copy
}

pub(crate) fn commands(ink: &[engine::InkCommand]) -> Vec<InkCommand> {
    ink.iter().map(command).collect()
}

fn command(command: &engine::InkCommand) -> InkCommand {
    match command {
        engine::InkCommand::Path { segments: path, even_odd, fill, stroke } => InkCommand::Path {
            segments: segments(path),
            even_odd: *even_odd,
            fill: fill.as_ref().map(paint),
            stroke: stroke.as_ref().map(|stroke| InkStroke {
                paint: paint(&stroke.paint),
                width: stroke.width,
                dashes: stroke.dashes.clone(),
                dash_offset: stroke.dash_offset,
                cap: stroke.cap,
                join: stroke.join,
                miter: stroke.miter,
            }),
        },
        engine::InkCommand::Image { png, width, height, transform, opacity } => InkCommand::Image {
            png: png.clone(),
            width: *width,
            height: *height,
            transform: *transform,
            opacity: *opacity,
        },
        engine::InkCommand::PushClip { segments: path, even_odd } => {
            InkCommand::PushClip { segments: segments(path), even_odd: *even_odd }
        }
        engine::InkCommand::PopClip => InkCommand::PopClip,
    }
}

fn segments(path: &[engine::InkSegment]) -> Vec<InkSegment> {
    path.iter()
        .map(|segment| match *segment {
            engine::InkSegment::Move(to) => InkSegment::Move(to),
            engine::InkSegment::Line(to) => InkSegment::Line(to),
            engine::InkSegment::Cubic(to) => InkSegment::Cubic(to),
            engine::InkSegment::Close => InkSegment::Close,
        })
        .collect()
}

fn paint(paint: &engine::InkPaint) -> InkPaint {
    match paint {
        engine::InkPaint::Solid { color, opacity } => InkPaint::Solid { color: *color, opacity: *opacity },
        engine::InkPaint::Linear { from, to, transform, spread, stops } => InkPaint::Linear {
            from: *from,
            to: *to,
            transform: *transform,
            spread: *spread,
            stops: stops.clone(),
        },
        engine::InkPaint::Radial { center, focus, radius, transform, spread, stops } => InkPaint::Radial {
            center: *center,
            focus: *focus,
            radius: *radius,
            transform: *transform,
            spread: *spread,
            stops: stops.clone(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_drawing_gives_the_same_shared_copy() {
        let ink = Arc::new(vec![
            engine::InkCommand::Path {
                segments: vec![engine::InkSegment::Move([0.0, 1.0]), engine::InkSegment::Close],
                even_odd: true,
                fill: Some(engine::InkPaint::Solid { color: [1, 2, 3], opacity: 0.5 }),
                stroke: None,
            },
            engine::InkCommand::PopClip,
        ]);
        let first = shared(&ink);
        assert!(Arc::ptr_eq(&first, &shared(&ink)));
        assert_eq!(first[0], InkCommand::Path {
            segments: vec![InkSegment::Move([0.0, 1.0]), InkSegment::Close],
            even_odd: true,
            fill: Some(InkPaint::Solid { color: [1, 2, 3], opacity: 0.5 }),
            stroke: None,
        });
        assert!(!Arc::ptr_eq(&first, &shared(&Arc::new(ink.to_vec()))));
    }
}
