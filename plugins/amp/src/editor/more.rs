use super::*;
use crate::slots::MORE_KNOBS;
use nih_plug_egui::egui::{CornerRadius, Painter, Stroke, StrokeKind};

// The More side of a pedal (#480, the plate picked on the issue): a pedal whose kind has a More
// list wears a small icon at the foot of its face, left of the footswitch. A click on it raises
// a plate over the lower part of the face, in the pedal's own paint, with the More knobs on it;
// the knobs above it and the footswitch stay in sight and in reach, and the icon, which stays
// where it was and lights, takes the plate down again. A pedal with no More list has no icon, so
// the pedals of today look as they did. Every place is from the pedal's top centre (`face.center_top()`)

/// Which of a pedal's two views the window shows. Not a parameter and not stored: it is what the
/// window shows, like a scroll position, so every pedal opens on its face
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PedalView {
    Face,
    More,
}

/// The icon: a small round button of three dots, left of the footswitch (`PEDAL_SWITCH`)
pub(crate) const MORE_ICON: Vec2 = vec2(-57.0, 273.0);
const MORE_ICON_RADIUS: f32 = 11.0;
/// The side of the icon's hit area: wider than the icon, so that at the least zoom
/// (`MIN_ZOOM`, 0.45) it is still about 21 pixels across. It stands inside the pedal
pub(crate) const MORE_ICON_HIT: f32 = 48.0;
/// The plate: from `MORE_PLATE_TOP` to `MORE_PLATE_BOTTOM` down the face, `MORE_PLATE_HALF` either
/// side of the middle (the face is 90 either side). Over the Level knob of a trio and the lower
/// knob of a diagonal pair, under the upper knobs and over the footswitch's row, which it clears
const MORE_PLATE_TOP: f32 = 142.0;
const MORE_PLATE_BOTTOM: f32 = 247.0;
const MORE_PLATE_HALF: f32 = 84.0;
const MORE_PLATE_CORNER: f32 = 7.0;
/// The middle of the knobs' row
/// The tape under a knob reaches `MORE_TAPE_REACH` below its middle; the upper knobs' tapes on a
/// trio reach 140, so the plate stands under them
const MORE_KNOBS_Y: f32 = 175.0;
#[cfg(test)]
pub(crate) const MORE_TAPE_REACH: f32 = 67.0;
/// How far apart the knobs stand (three of the trio's size and their scales fit the plate)
const MORE_KNOB_PITCH: f32 = 52.0;
pub(crate) const MORE_KNOB_RADIUS: f32 = 15.0;

/// What a pedal's More list is: how many of a slot's `MORE_KNOBS` a kind uses, and what each is
/// called. The window is given `SHIPPED`; a test gives it a list for a kind that has none yet,
/// to draw the whole of the pattern before the first pedal uses it
#[derive(Clone, Copy)]
pub(crate) struct MoreLists {
    pub count: fn(EffectKind) -> usize,
    pub caption: fn(EffectKind, usize) -> &'static str,
}

/// The lists the plugin ships: each kind's own (`EffectKind::more_count`). Each pedal's issue
/// names the knobs of its list here
pub(crate) const SHIPPED: MoreLists =
    MoreLists { count: EffectKind::more_count, caption: shipped_caption };

fn shipped_caption(_: EffectKind, _: usize) -> &'static str {
    "More"
}

/// The views the window shows of its pedals, by slot: a bit for each slot that shows its More side.
/// Held by the window for the session and never stored (`View::views`)
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Views(u16);

impl Views {
    pub(crate) fn of(self, slot: u8) -> PedalView {
        if self.0 >> slot & 1 == 1 {
            PedalView::More
        } else {
            PedalView::Face
        }
    }

    pub(crate) fn turned(self, slot: u8) -> Views {
        Views(self.0 ^ (1 << slot))
    }

    /// Only the slots in the chain keep a view: a pedal taken out, or another put on its slot,
    /// opens on its face
    pub(crate) fn kept_for(self, chain: &Chain) -> Views {
        let held = chain.blocks().iter().fold(0_u16, |bits, block| bits | 1 << block.slot);
        Views(self.0 & held)
    }
}

/// The icon's hit area for a pedal whose top centre is `top`
pub(crate) fn icon_hit(top: Pos2) -> Rect {
    Rect::from_center_size(top + MORE_ICON, Vec2::splat(MORE_ICON_HIT))
}

/// The plate over the face of the pedal whose top centre is `top`
pub(crate) fn plate_rect(top: Pos2) -> Rect {
    Rect::from_min_max(
        top + vec2(-MORE_PLATE_HALF, MORE_PLATE_TOP),
        top + vec2(MORE_PLATE_HALF, MORE_PLATE_BOTTOM),
    )
}

/// Where the `count` knobs of the plate stand, in a row about the middle
pub(crate) fn knob_places(count: usize) -> Vec<Vec2> {
    let first = -MORE_KNOB_PITCH * (count as f32 - 1.0) / 2.0;
    (0..count).map(|index| vec2(first + MORE_KNOB_PITCH * index as f32, MORE_KNOBS_Y)).collect()
}

/// The icon at `center`, lit while the More side is showing
pub(crate) fn paint_icon(
    painter: &Painter,
    center: Pos2,
    paint: Color32,
    lit: bool,
    hovered: bool,
) {
    let rim = theme::blend(paint, theme::SILK, 0.55);
    painter.circle_filled(
        center,
        MORE_ICON_RADIUS,
        Color32::from_black_alpha(if hovered { 170 } else { 125 }),
    );
    painter.circle_stroke(
        center,
        MORE_ICON_RADIUS,
        Stroke::new(1.4_f32, if lit { ui::BRASS } else { rim }),
    );
    let dot = if lit { ui::BRASS } else { theme::SILK };
    for step in [-1.0_f32, 0.0, 1.0] {
        painter.circle_filled(center + vec2(5.6 * step, 0.0), 1.9, dot);
    }
}

/// The plate in the pedal's own paint: the paint taken toward black, a lit lip along its top
/// edge and a shadow above it,
fn paint_plate(painter: &Painter, plate: Rect, paint: Color32) {
    let corner = CornerRadius::same(MORE_PLATE_CORNER as u8);
    painter.rect_filled(
        Rect::from_min_max(
            plate.min - vec2(0.0, 5.0),
            vec2(plate.right(), plate.top() + 1.0).to_pos2(),
        ),
        corner,
        Color32::from_black_alpha(80),
    );
    painter.rect_filled(plate, corner, theme::blend(paint, Color32::BLACK, 0.58));
    painter.rect_stroke(
        plate,
        corner,
        Stroke::new(1.5_f32, theme::blend(paint, theme::SILK, 0.35)),
        StrokeKind::Inside,
    );
    painter.line_segment(
        [plate.left_top() + vec2(8.0, 2.5), plate.right_top() + vec2(-8.0, 2.5)],
        Stroke::new(1.5_f32, theme::blend(paint, theme::SILK, 0.7)),
    );
}

impl Pedals<'_> {
    /// The More side of the block on a slot of its own: the icon, and while the pedal shows its More
    /// side the plate with its knobs. Drawn after the face, which it covers in part. A block
    /// whose kind has no list gets nothing. `face` is the pedal's top face
    ///
    /// A pedal on its own slot (`Src::Own`) has no More parameters until its own issue gives it
    /// some: its list is empty here whatever the kind says
    pub(super) fn more_layer(&self, ui: &mut Ui, src: Src, block: Block, face: Rect) {
        let count = (self.more.count)(block.kind).min(MORE_KNOBS);
        let Src::Slot(..) = src else { return };
        if count == 0 {
            return;
        }
        let top = face.center_top();
        let slot = block.slot;
        let paint = kind_look(block.kind).paint;
        let open = self.views.get().of(slot) == PedalView::More;

        if open {
            let plate = plate_rect(top);
            // The plate takes every click and drag over it, so that the knobs of the face under
            // it, painted before it, answer nothing while it covers them
            ui.interact(plate, Id::new(("more-plate", slot)), Sense::click_and_drag());
            paint_plate(ui.painter(), plate, paint);
            let knobs = self.params.more_of_slot(slot as usize).knobs();
            for (index, offset) in knob_places(count).into_iter().enumerate() {
                param_knob(
                    ui,
                    self.setter,
                    knobs[index],
                    top + offset,
                    MORE_KNOB_RADIUS,
                    (self.more.caption)(block.kind, index),
                    None,
                );
            }
        }

        let response = ui
            .interact(icon_hit(top), Id::new(("more-icon", slot)), Sense::click())
            .on_hover_text(if open { "Back to the face" } else { "More" });
        if response.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
        }
        paint_icon(ui.painter(), top + MORE_ICON, paint, open, response.hovered());
        if response.clicked() {
            self.views.set(self.views.get().turned(slot));
            // The window paints only when asked (ADR 0006): this frame drew the old view
            ui.ctx().request_repaint();
        }
    }
}
