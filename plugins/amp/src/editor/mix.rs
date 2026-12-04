use nih_plug_egui::egui::{
    vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, StrokeKind, Ui,
};

use super::*;

// Split-Island Modular Pod Console (1320 x 138):
// Sleek horizontal brushed-pewter mounting rail carrying separate sculpted midnight-slate
// hardware module pods (4 pods in single mode, 5 pods in dual mode) separated by 16pt open
// pewter track spans with machined rail bolts.
const POD_MARGIN_X: f32 = 16.0;
const POD_MARGIN_Y: f32 = 8.0;
const POD_GAP: f32 = 16.0;
const POD_CORNER: f32 = 7.0;
const CAPTION_SIZE: f32 = 12.0;
const KNOB_RADIUS: f32 = 15.0;
const FADER_LENGTH: f32 = 140.0;
const MIC_STEPPER_WIDTH: f32 = 66.0;

const COOL_WHITE: Color32 = Color32::from_rgb(228, 236, 244);
const COOL_SUBTLE: Color32 = Color32::from_rgb(184, 198, 214);
const POD_FILL: Color32 = Color32::from_rgb(20, 29, 40);
const PILL_FILL: Color32 = Color32::from_rgb(13, 19, 27);

/// Top-edge steel XLR/TRS entry port positions on the mixer pods for mic-return cables.
pub(crate) fn mic_return_ports(mix_bar: Rect, two: bool) -> [Pos2; 2] {
    let pod_top = mix_bar.top() + POD_MARGIN_Y;
    if two {
        [Pos2::new(mix_bar.left() + 710.0, pod_top), Pos2::new(mix_bar.left() + 746.0, pod_top)]
    } else {
        let p = Pos2::new(mix_bar.left() + 512.0, pod_top);
        [p, p]
    }
}

fn paint_pod(painter: &Painter, rect: Rect) {
    // Drop shadow onto the brushed-pewter mounting rail
    painter.rect_filled(rect.translate(vec2(0.0, 4.0)), POD_CORNER, Color32::from_black_alpha(145));
    // Sculpted midnight-slate hardware pod body
    painter.rect_filled(rect, POD_CORNER, POD_FILL);
    painter.rect_stroke(
        rect,
        POD_CORNER,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(154, 172, 192, 76)),
        StrokeKind::Inside,
    );
    // Crisp top inner icy-silver specular hairline
    painter.line_segment(
        [rect.left_top() + vec2(POD_CORNER, 1.5), rect.right_top() + vec2(-POD_CORNER, 1.5)],
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(214, 228, 242, 34)),
    );
    // 4 tiny corner mounting screws
    for (sx, sy) in [
        (rect.left() + 8.0, rect.top() + 8.0),
        (rect.right() - 8.0, rect.top() + 8.0),
        (rect.left() + 8.0, rect.bottom() - 8.0),
        (rect.right() - 8.0, rect.bottom() - 8.0),
    ] {
        let at = Pos2::new(sx, sy);
        painter.circle_filled(at, 2.5, Color32::from_rgb(108, 120, 134));
        painter.circle_filled(at, 1.1, Color32::from_rgb(28, 36, 46));
    }
}

fn paint_rail_bolts(painter: &Painter, gap_center_x: f32, plate: Rect) {
    for dy in [-32.0, 32.0] {
        let at = Pos2::new(gap_center_x, plate.center().y + dy);
        painter.circle_filled(at, 3.6, Color32::from_rgb(30, 38, 48));
        painter.circle_filled(at, 2.7, Color32::from_rgb(156, 168, 180));
        painter.circle_filled(at, 1.1, Color32::from_rgb(24, 30, 38));
    }
}

fn paint_xlr_boot(painter: &Painter, port: Pos2) {
    // Styled top-edge machined steel XLR/TRS entry boot
    let collar = Rect::from_center_size(port + vec2(0.0, 1.0), vec2(18.0, 8.0));
    painter.rect_filled(collar, 2.5, Color32::from_rgb(138, 150, 164));
    painter.rect_stroke(
        collar,
        2.5,
        Stroke::new(1.0_f32, Color32::from_rgb(206, 218, 230)),
        StrokeKind::Inside,
    );
    let boot = Rect::from_center_size(port - vec2(0.0, 5.0), vec2(12.0, 8.0));
    painter.rect_filled(boot, 2.0, Color32::from_rgb(22, 27, 34));
    painter.circle_filled(port + vec2(0.0, 1.0), 2.2, Color32::from_rgb(18, 24, 32));
}

fn console_knob<P: Param>(
    ui: &mut Ui,
    setter: &ParamSetter,
    param: &P,
    center_x: f32,
    cy: f32,
    caption: &str,
) {
    let painter = ui.painter();
    painter.text(
        Pos2::new(center_x, cy - 33.0),
        Align2::CENTER_CENTER,
        caption.to_uppercase(),
        FontId::proportional(11.5),
        COOL_WHITE,
    );

    let knob_center = Pos2::new(center_x, cy - 2.0);
    ui::bare_param_knob(ui, setter, param, knob_center, KNOB_RADIUS);

    let norm = param.unmodulated_normalized_value();
    let value = param.normalized_value_to_string(norm, true);
    let galley =
        ui.painter().layout_no_wrap(value.to_uppercase(), FontId::monospace(11.0), COOL_WHITE);
    let pill_w = (galley.size().x + 12.0).max(40.0);
    let pill =
        Rect::from_min_size(Pos2::new(center_x - pill_w * 0.5, cy + 20.0), vec2(pill_w, 18.0));
    let p = ui.painter();
    p.rect_filled(pill, 4.0, PILL_FILL);
    p.rect_stroke(
        pill,
        4.0,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(136, 156, 178, 85)),
        StrokeKind::Inside,
    );
    p.galley(pill.center() - galley.size() * 0.5, galley, COOL_WHITE);
}

impl Pedals<'_> {
    /// Split-Island Modular Pod Console mounted beneath the brushed-pewter & smoked-ash shelf.
    /// Returns the output jack position.
    pub(super) fn mix_plate(&self, ui: &mut Ui, plate: Rect) -> Pos2 {
        let (params, setter) = (self.params, self.setter);
        let paint = Plate::BlackAnodised.color();
        let cy = plate.center().y;
        let two = params.amp2_on.value();

        // 1. Sleek horizontal brushed-pewter mounting rail
        ui::artwork::paint_sprite(ui.painter(), plate, ui::artwork::MIX_PLATE);

        // 2. Pod rectangles (4 in single mode, 5 in dual mode), identically centered vertically
        let pod_top = plate.top() + POD_MARGIN_Y;
        let pod_bot = plate.bottom() - POD_MARGIN_Y;
        let pod_widths: &[f32] =
            if two { &[164.0, 390.0, 252.0, 200.0, 218.0] } else { &[300.0, 360.0, 280.0, 300.0] };
        let mut pods = Vec::with_capacity(pod_widths.len());
        let mut px = plate.left() + POD_MARGIN_X;
        for (idx, &w) in pod_widths.iter().enumerate() {
            let r = Rect::from_min_max(Pos2::new(px, pod_top), Pos2::new(px + w, pod_bot));
            paint_pod(ui.painter(), r);
            pods.push(r);
            if idx + 1 < pod_widths.len() {
                paint_rail_bolts(ui.painter(), r.right() + POD_GAP * 0.5, plate);
            }
            px += w + POD_GAP;
        }

        // Top-edge steel XLR/TRS boots on the Mic/Res pod
        let ports = mic_return_ports(plate, two);
        paint_xlr_boot(ui.painter(), ports[0]);
        if two {
            paint_xlr_boot(ui.painter(), ports[1]);
        }

        // Pod 1: AMPS switcher (offset slightly downward so "AMPS" has equal top/bottom padding)
        let amps_frame = Rect::from_min_max(
            Pos2::new(plate.left() + 38.0, cy - 34.0),
            Pos2::new(plate.left() + 158.0, cy + 40.0),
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

        let mic_res_pod;
        let mic_type_pod;
        let cabs_out_pod;
        if two {
            // Pod 2: BLEND crossfader
            let blend_pod = pods[1];
            let fader_left = Pos2::new(blend_pod.left() + 82.0, cy);
            ui.painter().text(
                Pos2::new(blend_pod.left() + 42.0, cy),
                Align2::CENTER_CENTER,
                "AMP 1",
                FontId::proportional(12.5),
                COOL_WHITE,
            );
            ui::crossfader_horizontal(
                ui,
                setter,
                &params.amp_blend,
                fader_left,
                FADER_LENGTH,
                COOL_WHITE,
            );
            ui.painter().text(
                Pos2::new(fader_left.x + FADER_LENGTH + 40.0, cy),
                Align2::CENTER_CENTER,
                "AMP 2",
                FontId::proportional(12.5),
                COOL_WHITE,
            );
            let blend = params.amp_blend.unmodulated_normalized_value();
            let blend_str = params.amp_blend.normalized_value_to_string(blend, true);
            let galley = ui.painter().layout_no_wrap(
                blend_str.to_uppercase(),
                FontId::monospace(12.0),
                COOL_WHITE,
            );
            ui::widgets::label_tape(
                ui.painter(),
                Pos2::new(fader_left.x + FADER_LENGTH + 98.0, cy - (galley.size().y + 4.0) * 0.5),
                &blend_str,
                12.0,
            );
            mic_res_pod = pods[2];
            mic_type_pod = pods[3];
            cabs_out_pod = pods[4];
        } else {
            ui.painter().text(
                Pos2::new(amps_frame.right() + 74.0, cy),
                Align2::CENTER_CENTER,
                "ADD AMP 2",
                FontId::proportional(12.0),
                COOL_SUBTLE,
            );
            mic_res_pod = pods[1];
            mic_type_pod = pods[2];
            cabs_out_pod = pods[3];
        }

        // Mic & Res Pod
        let mic_x = if two { mic_res_pod.left() + 62.0 } else { mic_res_pod.left() + 110.0 };
        let res_x = if two { mic_res_pod.right() - 62.0 } else { mic_res_pod.right() - 110.0 };
        console_knob(ui, setter, &params.cab_mic, mic_x, cy, "Mic");
        console_knob(ui, setter, &params.cab_res, res_x, cy, "Res");

        // Mic Type Pod
        let mic_center_x = mic_type_pod.center().x;
        ui.painter().text(
            Pos2::new(mic_center_x, cy - 22.0),
            Align2::CENTER_CENTER,
            "MIC TYPE",
            FontId::proportional(CAPTION_SIZE),
            COOL_WHITE,
        );
        let mic_shown = params.cab_mic_type.value();
        let stepper_at = Pos2::new(mic_center_x, cy + 10.0);
        if let Some(step) =
            stepper(ui, stepper_at, MIC_STEPPER_WIDTH, mic_shown.short_name(), "mic")
        {
            setter.begin_set_parameter(&params.cab_mic_type);
            setter.set_parameter(&params.cab_mic_type, neighbour_mic(mic_shown, step));
            setter.end_set_parameter(&params.cab_mic_type);
        }

        // Cabs & Out Pod
        let out = Pos2::new(cabs_out_pod.right() - 52.0, cy + 10.0);
        let cabs_center_x =
            if two { cabs_out_pod.left() + 72.0 } else { cabs_out_pod.left() + 102.0 };
        ui.painter().text(
            Pos2::new(cabs_center_x, cy - 28.0),
            Align2::CENTER_CENTER,
            "CABS",
            FontId::proportional(CAPTION_SIZE),
            COOL_WHITE,
        );
        param_switch(
            ui,
            setter,
            &params.cab_on,
            Pos2::new(cabs_center_x + 20.0, cy + 10.0),
            Pos2::new(cabs_center_x - 20.0, cy + 10.0),
        );
        ui.painter().text(
            Pos2::new(out.x, cy - 28.0),
            Align2::CENTER_CENTER,
            "OUT",
            FontId::proportional(CAPTION_SIZE),
            COOL_WHITE,
        );
        jack_socket(ui, out);
        out
    }
}
