//! Keeps the footer's buttons in one row: before the window opens, every
//! row any page can show is measured in the window's language and font, and
//! the window grows if the widest one wouldn't fit. Buttons never wrap.

use bach_pack::i18n::Key;
use bach_pack::manifest::Manifest;
use bach_pack::style::layout::{Arrangement, Buttons, Footer, Panel, Surface};
use gpui::{font, px, App, FontWeight, SharedString, TextRun, WindowTextSystem};

use crate::texts::Texts;

/// The space between two buttons, and between them and the footer line.
pub const BUTTON_GAP: f32 = 8.;
/// What a waiting button's spinner adds to its width.
const SPINNER: f32 = 20.;

/// One button as it may be drawn: its label, and whether it can spin.
struct Button {
    label: String,
    spins: bool,
}

/// Widens `layout` (and its `content_width`) until the widest footer fits.
pub fn fit(layout: &mut Arrangement, manifest: &Manifest, texts: &Texts, face: &SharedString, removing: bool, cx: &App) {
    let system = WindowTextSystem::new(cx.text_system().clone());
    let mut medium = font(face.clone());
    medium.weight = FontWeight::MEDIUM;
    let size = px(layout.text_size);
    let measure = |label: &str| {
        // A custom text may carry a line break; a button draws one line.
        let label: SharedString = label.replace('\n', " ").into();
        let run = TextRun {
            len: label.len(),
            font: medium.clone(),
            color: gpui::black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        f32::from(system.shape_line(label, size, &[run], None).width)
    };
    // The side padding, and the hairline of an outline button.
    let frame = 2. * ((layout.button_height - 12.) / 2.).max(8.) + 2.;
    let beside = layout.footer != Footer::Above && matches!(layout.buttons, Buttons::Right | Buttons::Left);
    let need = rows(manifest, texts, removing)
        .iter()
        .map(|row| {
            let widths = row.iter().map(|button| measure(&button.label) + frame + if button.spins { SPINNER } else { 0. });
            row_width(widths, beside)
        })
        .fold(0., f32::max);
    widen(layout, need);
}

/// A row's width with its gaps. Beside the buttons the footer line takes
/// whatever is left, but its gap stays.
fn row_width(buttons: impl ExactSizeIterator<Item = f32>, beside: bool) -> f32 {
    let gaps = buttons.len().saturating_sub(1) + usize::from(beside);
    buttons.sum::<f32>() + gaps as f32 * BUTTON_GAP
}

/// Makes the column the buttons sit in at least `need` points wide.
fn widen(layout: &mut Arrangement, need: f32) {
    // Room for rounding.
    let need = need.ceil() + 2.;
    let [_, right, _, left] = layout.padding;
    let panel = match layout.panel {
        Panel::Left | Panel::Right => layout.panel_size,
        _ => 0.,
    };
    // A card pads its content by 32 on each side, inside a hairline.
    let card = if layout.surface == Surface::Card { 66. } else { 0. };
    let room = layout.width - panel - left - right - card;
    layout.width += (need - room).max(0.);
    layout.content_width = layout.content_width.map(|width| width.max(need));
}

/// Every footer row the pages of this run can show.
fn rows(manifest: &Manifest, texts: &Texts, removing: bool) -> Vec<Vec<Button>> {
    let button = |key: Key| Button { label: texts.get(key), spins: false };
    let spinning = |key: Key| Button { label: texts.get(key), spins: true };
    let mut rows = Vec::new();

    // The first page, with each name its main button can have.
    let actions: &[Key] = if removing {
        &[Key::remove_button]
    } else {
        &[Key::install_button, Key::reinstall_button, Key::update_button, Key::downgrade_button]
    };
    for &action in actions {
        let mut row = vec![button(Key::cancel), button(action)];
        // Repair only stands beside Reinstall.
        if action == Key::reinstall_button && !manifest.online {
            row.push(button(Key::repair_button));
        }
        rows.push(row);
    }

    // The page after a failure, whose second button changes as it's used.
    for support in [Key::support_save, Key::support_saved, Key::support_failed] {
        rows.push(vec![button(Key::close), button(support), button(Key::retry)]);
        rows.push(vec![button(Key::close), button(support), spinning(Key::close_app)]);
    }

    let link = if removing {
        manifest.uninstall.feedback_url.is_some().then_some(Key::feedback)
    } else {
        (manifest.install.website_button && manifest.app.website.is_some()).then_some(Key::website)
    };
    let mut done: Vec<Button> = link.into_iter().map(button).collect();
    done.push(button(Key::close));
    if !removing && manifest.install.open_button {
        done.push(button(Key::open));
    }
    rows.push(done);
    if removing {
        return rows;
    }

    if manifest.locale.license.is_some() {
        rows.push(vec![button(Key::cancel), button(Key::license_accept)]);
    }
    if let Some(access) = &manifest.access {
        let mut row = vec![button(Key::cancel), spinning(Key::access_button)];
        if access.get_key_url.is_some() {
            row.push(button(Key::access_get));
        }
        rows.push(row);
    }
    for requirement in &manifest.requirements {
        let get = texts.with(Key::requirement_button, &[("requirement", requirement.name.as_str())]);
        rows.push(vec![button(Key::cancel), button(Key::retry), button(Key::requirement_skip), Button { label: get, spins: false }]);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_that_fits_leaves_the_window_alone() {
        let mut layout = Arrangement::default_window();
        let before = layout;
        widen(&mut layout, 300.);
        assert_eq!(layout, before);
    }

    #[test]
    fn a_wider_row_widens_the_window_and_the_content() {
        let mut layout = Arrangement::default_window();
        layout.content_width = Some(400.);
        widen(&mut layout, 600.);
        let [_, right, _, left] = layout.padding;
        assert_eq!(layout.width - left - right, 602.);
        assert_eq!(layout.content_width, Some(602.));
    }

    #[test]
    fn a_side_panel_and_a_card_take_their_share() {
        let mut layout = Arrangement::default_window();
        layout.panel = Panel::Right;
        layout.panel_size = 240.;
        layout.surface = Surface::Card;
        widen(&mut layout, 500.);
        let [_, right, _, left] = layout.padding;
        assert_eq!(layout.width - 240. - left - right - 66., 502.);
    }

    #[test]
    fn gaps_count_between_buttons_and_the_line() {
        assert_eq!(row_width([100., 100.].into_iter(), false), 208.);
        assert_eq!(row_width([100., 100.].into_iter(), true), 216.);
    }
}
