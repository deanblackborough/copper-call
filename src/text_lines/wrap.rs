// Where each row of a text starts once long lines are wrapped. Nothing in here
// draws anything.

/// The byte each row starts at, when `text` is wrapped to `width`. A line breaks
/// wherever the edge falls, even mid-word.
// `impl FnMut(char) -> f32` takes any function or closure that answers how wide
// a character is. `FnMut` lets it change something of its own as it goes, such
// as a note of the answers it has given.
pub fn row_starts(text: &str, width: f32, mut width_of: impl FnMut(char) -> f32) -> Vec<usize> {
    let mut starts: Vec<usize> = vec![0];
    let mut row_width: f32 = 0.0;

    // Each character, with the byte it starts at.
    for (position, character) in text.char_indices() {
        if character == '\n' {
            // The next row starts after the break, which is one byte.
            starts.push(position + 1);
            row_width = 0.0;
            continue;
        }

        let character_width: f32 = width_of(character);
        // A row takes at least one character, however narrow the window.
        if row_width > 0.0 && row_width + character_width > width {
            starts.push(position);
            row_width = 0.0;
        }
        row_width += character_width;
    }

    // These are kept from one redraw to the next, so hand back the room set aside
    // for adding more.
    starts.shrink_to_fit();
    starts
}
