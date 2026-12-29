//! The shape of the mouse pointer, OSC 22. Terminals that do not know it ignore it.

/// Gives the pointer back, first by its name and then, for kitty, as it was before.
pub const END: &str = "\x1b]22;default\x1b\\\x1b]22;\x1b\\";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Shape {
    #[default]
    Default,
    /// Something that a click presses.
    Hand,
    /// A border that can be moved to the left and right.
    Resize,
    Text,
    /// A card that the mouse has lifted.
    Grabbing,
}

/// The shape that the terminal shows now.
#[derive(Debug, Default)]
pub struct Shown(Shape);

impl Shown {
    /// What to write so that the terminal shows this shape. Empty if it does already.
    pub fn update(&mut self, shape: Shape) -> String {
        if std::mem::replace(&mut self.0, shape) == shape {
            return String::new();
        }
        let name = match shape {
            Shape::Default => "default",
            Shape::Hand => "pointer",
            Shape::Resize => "ew-resize",
            Shape::Text => "text",
            Shape::Grabbing => "grabbing",
        };
        format!("\x1b]22;{name}\x1b\\")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shape_is_sent_once_and_taken_back_at_the_end() {
        let mut shown = Shown::default();
        assert_eq!(shown.update(Shape::Default), "");
        assert_eq!(shown.update(Shape::Hand), "\x1b]22;pointer\x1b\\");
        assert_eq!(shown.update(Shape::Hand), "");
        assert_eq!(shown.update(Shape::Default), "\x1b]22;default\x1b\\");
        assert!(END.contains("22;default\x1b"));
    }
}
