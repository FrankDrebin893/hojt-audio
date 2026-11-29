use nih_plug_egui::egui::{vec2, Color32, Pos2, Rect, Stroke, StrokeKind, Ui};

use super::*;

// Horizontal Mix & Cabinet Console Bar mounted flush under the walnut shelf.
// Sections left to right: Amps (1/2) | Blend (when two) | Mic & Res | Mic Type | Cabs & Out.
pub(super) const MIX_BAR_CORNER: f32 = 8.0;
const DIVIDER_PAD_Y: f32 = 16.0;
const CAPTION_SIZE: f32 = 12.0;
const KNOB_RADIUS: f32 = 15.0;
const FADER_LENGTH: f32 = 120.0;
const MIC_STEPPER_WIDTH: f32 = 58.0;

impl Pedals<'_> {
    /// Horizontal Mix & Cabinet Console Bar mounted beneath the walnut studio shelf.
    /// Returns the output jack position.
    pub(super) fn mix_plate(&self, ui: &mut Ui, plate: Rect) -> Pos2 {
        let (params, setter) = (self.params, self.setter);
        let paint = Plate::BlackAnodised.color();
        let cy = plate.center().y;

        {
            let painter = ui.painter();
            painter.rect_filled(
                plate.translate(vec2(0.0, 6.0)),
                MIX_BAR_CORNER,
                Color32::from_black_alpha(150),
            );
            painter.rect_filled(plate, MIX_BAR_CORNER, paint);
            painter.rect_filled(
                Rect::from_min_size(plate.min, vec2(plate.width(), 5.0)),
                0.0,
                Color32::from_black_alpha(110),
            );
            painter.rect_stroke(
                plate,
                MIX_BAR_CORNER,
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(235, 224, 205, 36)),
                StrokeKind::Inside,
            );
        }

        let divider = |ui: &Ui, x: f32| {
            ui.painter().line_segment(
                [
                    Pos2::new(x, plate.top() + DIVIDER_PAD_Y),
                    Pos2::new(x, plate.bottom() - DIVIDER_PAD_Y),
                ],
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(235, 224, 205, 34)),
            );
        };

        let two = params.amp2_on.value();

        // 1. AMPS switcher (28..148, divider at 174)
        let amps_left = plate.left() + 28.0;
        let amps_frame = Rect::from_min_max(
            Pos2::new(amps_left, plate.top() + 22.0),
            Pos2::new(amps_left + 120.0, plate.bottom() - 22.0),
        );
        let icon = ui::amps_icon(ui, amps_frame, paint, two, "amps");
        if icon.clicked() {
            setter.begin_set_parameter(&params.amp2_on);
            setter.set_parameter(&params.amp2_on, !two);
            setter.end_set_parameter(&params.amp2_on);
        }
        icon.on_hover_text(if two {
            "Two amps: click for one"
        } else {
            "One amp: click to add a second"
        });
        let mut cursor_x = amps_frame.right() + 26.0;
        divider(ui, cursor_x);
        cursor_x += 26.0;

        // 2. BLEND crossfader (only when two amps are active)
        if two {
            silk_label(ui.painter(), Pos2::new(cursor_x + 20.0, cy), "Amp 1", 13.0);
            let fader_left = Pos2::new(cursor_x + 58.0, cy);
            ui::crossfader_horizontal(
                ui,
                setter,
                &params.amp_blend,
                fader_left,
                FADER_LENGTH,
                theme::SILK,
            );
            silk_label(
                ui.painter(),
                Pos2::new(fader_left.x + FADER_LENGTH + 40.0, cy),
                "Amp 2",
                13.0,
            );
            let blend = params.amp_blend.unmodulated_normalized_value();
            ui::widgets::label_tape(
                ui.painter(),
                Pos2::new(fader_left.x + FADER_LENGTH + 96.0, cy),
                &params.amp_blend.normalized_value_to_string(blend, true),
                12.0,
            );
            cursor_x = fader_left.x + FADER_LENGTH + 144.0;
        } else {
            silk_label(ui.painter(), Pos2::new(cursor_x + 64.0, cy), "ADD AMP 2", 12.0);
            cursor_x += 130.0;
        }
        divider(ui, cursor_x);
        cursor_x += 34.0;

        // 3. MIC and RES knobs (placed at cy - 12.0 so caption + value tape stay well inside the bar)
        for ((param, caption), offset) in
            [(&params.cab_mic, "Mic"), (&params.cab_res, "Res")].into_iter().zip([36.0, 148.0])
        {
            param_knob(
                ui,
                setter,
                param,
                Pos2::new(cursor_x + offset, cy - 12.0),
                KNOB_RADIUS,
                caption,
                None,
            );
        }
        cursor_x += 206.0;
        divider(ui, cursor_x);
        cursor_x += 28.0;

        // 4. MIC TYPE stepper (caption above, stepper below, generous horizontal clearance)
        let mic_center_x = cursor_x + 60.0;
        silk_label(ui.painter(), Pos2::new(mic_center_x, cy - 22.0), "Mic Type", CAPTION_SIZE);
        let mic_shown = params.cab_mic_type.value();
        let stepper_at = Pos2::new(mic_center_x, cy + 10.0);
        if let Some(step) =
            stepper(ui, stepper_at, MIC_STEPPER_WIDTH, mic_shown.short_name(), "mic")
        {
            setter.begin_set_parameter(&params.cab_mic_type);
            setter.set_parameter(&params.cab_mic_type, neighbour_mic(mic_shown, step));
            setter.end_set_parameter(&params.cab_mic_type);
        }
        cursor_x = mic_center_x + 86.0;
        divider(ui, cursor_x);

        // 5. CABS switch + LED & OUT jack at the right end
        let out = Pos2::new(plate.right() - 48.0, cy + 10.0);
        let cabs_center_x = plate.right() - 166.0;
        silk_label(ui.painter(), Pos2::new(cabs_center_x, cy - 22.0), "Cabs", CAPTION_SIZE);
        param_switch(
            ui,
            setter,
            &params.cab_on,
            Pos2::new(cabs_center_x + 20.0, cy + 10.0),
            Pos2::new(cabs_center_x - 20.0, cy + 10.0),
        );
        silk_label(ui.painter(), Pos2::new(out.x, cy - 22.0), "Out", CAPTION_SIZE);
        jack_socket(ui, out);
        out
    }
}
