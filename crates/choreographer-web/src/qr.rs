//! The QR code of the phone page, which `choreographer web --tailscale` prints, so that the phone's
//! camera can open the page. Two modules share a terminal line, as a half block.

use std::io;

use crate::style::Style;
use qrcode::{Color, EcLevel, QrCode};
use rustix::termios::tcgetwinsize;

/// Empty modules around the code on every side, as the QR standard asks for.
const QUIET: usize = 4;

/// The size of a terminal, in columns and rows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub columns: u16,
    pub rows: u16,
}

/// The size of the terminal that standard output is attached to, if it is known.
pub fn terminal_size() -> Option<Size> {
    let size = tcgetwinsize(io::stdout()).ok()?;
    Some(Size {
        columns: size.ws_col,
        rows: size.ws_row,
    })
}

/// The lines that show `address` as a QR code, without a line break at the end. Nothing when the
/// code could not be read reliably: without colors, in a terminal that is too small or of unknown
/// size, or when the address cannot be encoded.
pub fn render(address: &str, style: Style, terminal: Option<Size>) -> Option<String> {
    if !style.has_colors() {
        return None;
    }
    let terminal = terminal.filter(|size| size.columns > 0 && size.rows > 0)?;
    let code = QrCode::with_error_correction_level(address, EcLevel::L).ok()?;
    let modules = modules(&code);
    let columns = modules[0].len();
    let rows = modules.len() / 2;
    if usize::from(terminal.columns) < columns || usize::from(terminal.rows) < rows {
        return None;
    }
    Some(draw(&modules, style))
}

/// The modules of the code with its quiet zone, row by row. An empty row is added at the bottom
/// when the height is odd, so that every terminal line has two rows of modules.
fn modules(code: &QrCode) -> Vec<Vec<bool>> {
    let side = code.width();
    let colors = code.to_colors();
    let width = side + 2 * QUIET;
    let height = if width.is_multiple_of(2) {
        width
    } else {
        width + 1
    };
    (0..height)
        .map(|row| {
            (0..width)
                .map(|column| {
                    let inside = (QUIET..QUIET + side).contains(&row)
                        && (QUIET..QUIET + side).contains(&column);
                    inside && colors[(row - QUIET) * side + (column - QUIET)] == Color::Dark
                })
                .collect()
        })
        .collect()
}

/// One terminal line per pair of module rows: a full block for two dark modules, an upper or lower
/// half block for one, and a space for none.
fn draw(modules: &[Vec<bool>], style: Style) -> String {
    modules
        .chunks_exact(2)
        .map(|pair| {
            let (top, bottom) = (&pair[0], &pair[1]);
            let row: String = top
                .iter()
                .zip(bottom)
                .map(|(&top, &bottom)| match (top, bottom) {
                    (true, true) => '█',
                    (true, false) => '▀',
                    (false, true) => '▄',
                    (false, false) => ' ',
                })
                .collect();
            style.qr_row(&row)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Removes the escape codes, so that a test can read the modules.
    fn strip(text: &str) -> String {
        let mut plain = String::new();
        let mut chars = text.chars();
        while let Some(character) = chars.next() {
            if character == '\x1b' {
                chars.by_ref().find(|&c| c == 'm');
            } else {
                plain.push(character);
            }
        }
        plain
    }

    /// Reads the half blocks back into rows of modules, two rows per line.
    fn read_back(text: &str) -> Vec<Vec<bool>> {
        let mut rows = vec![Vec::new(), Vec::new()];
        let mut result = Vec::new();
        for line in strip(text).split('\n') {
            for character in line.chars() {
                let (top, bottom) = match character {
                    '█' => (true, true),
                    '▀' => (true, false),
                    '▄' => (false, true),
                    _ => (false, false),
                };
                rows[0].push(top);
                rows[1].push(bottom);
            }
            result.append(&mut rows);
            rows = vec![Vec::new(), Vec::new()];
        }
        result
    }

    /// The matrix of the crate with the quiet zone, and an empty row at the bottom when the height
    /// is odd.
    fn expected(address: &str) -> Vec<Vec<bool>> {
        let code = QrCode::with_error_correction_level(address, EcLevel::L).unwrap();
        let side = code.width();
        let colors = code.to_colors();
        let width = side + 2 * QUIET;
        let mut rows = vec![vec![false; width]; width];
        for (row, modules) in colors.chunks(side).enumerate() {
            for (column, color) in modules.iter().enumerate() {
                rows[row + QUIET][column + QUIET] = *color == Color::Dark;
            }
        }
        if !width.is_multiple_of(2) {
            rows.push(vec![false; width]);
        }
        rows
    }

    fn large() -> Option<Size> {
        Some(Size {
            columns: 200,
            rows: 200,
        })
    }

    #[test]
    fn the_lines_read_back_as_the_modules_of_the_code() {
        let address = "https://mac.tail1234.ts.net:8443";
        let text = render(address, Style::with_colors(), large()).unwrap();
        assert!(text.starts_with("\x1b[38;5;16m\x1b[48;5;231m"));
        assert_eq!(text.matches("\x1b[0m").count(), text.lines().count());
        assert_eq!(read_back(&text), expected(address));
    }

    #[test]
    fn the_code_is_left_out_when_it_cannot_be_read_reliably() {
        let address = "https://mac.tail1234.ts.net:8443";
        let text = render(address, Style::with_colors(), large()).unwrap();
        let columns = strip(&text).lines().next().unwrap().chars().count();
        let rows = text.lines().count();
        let fits = Some(Size {
            columns: columns as u16,
            rows: rows as u16,
        });
        assert!(render(address, Style::with_colors(), fits).is_some());
        let one_column_less = Some(Size {
            columns: columns as u16 - 1,
            rows: rows as u16,
        });
        assert!(render(address, Style::with_colors(), one_column_less).is_none());
        let one_row_less = Some(Size {
            columns: columns as u16,
            rows: rows as u16 - 1,
        });
        assert!(render(address, Style::with_colors(), one_row_less).is_none());
        assert!(render(address, Style::plain(), large()).is_none());
        assert!(render(address, Style::with_colors(), None).is_none());
        let zero = Some(Size {
            columns: 0,
            rows: 0,
        });
        assert!(render(address, Style::with_colors(), zero).is_none());
    }
}
