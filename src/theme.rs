use eframe::egui::{self,Color32,Stroke,Rounding,FontId,TextStyle};
pub const BACKGROUND:Color32=Color32::from_rgb(10,16,23);
pub const SIDEBAR:Color32=Color32::from_rgb(14,22,30);
pub const SURFACE:Color32=Color32::from_rgb(22,33,45);
pub const SURFACE_HOVER:Color32=Color32::from_rgb(28,48,57);
pub const ACCENT:Color32=Color32::from_rgb(92,225,182);
pub const TEXT:Color32=Color32::from_rgb(233,242,247);
pub const MUTED:Color32=Color32::from_rgb(157,181,194);

pub fn blend(a:Color32,b:Color32,t:f32)->Color32{
    let t=t.clamp(0.0,1.0);let f=|x:u8,y:u8|(x as f32*(1.0-t)+y as f32*t).round() as u8;
    Color32::from_rgb(f(a.r(),b.r()),f(a.g(),b.g()),f(a.b(),b.b()))
}

pub fn apply(ctx:&egui::Context){
    let mut style=(*ctx.style()).clone();
    style.spacing.item_spacing=egui::vec2(12.,10.);
    style.spacing.button_padding=egui::vec2(13.,8.);
    style.spacing.interact_size=egui::vec2(40.,34.);
    style.spacing.slider_width=180.;
    style.spacing.combo_width=140.;
    style.text_styles.insert(TextStyle::Heading,FontId::proportional(25.));
    style.text_styles.insert(TextStyle::Body,FontId::proportional(14.5));
    style.text_styles.insert(TextStyle::Button,FontId::proportional(14.));
    style.text_styles.insert(TextStyle::Small,FontId::proportional(12.));
    let mut v=egui::Visuals::dark();
    v.panel_fill=BACKGROUND;
    v.window_fill=SURFACE;
    v.window_stroke=Stroke::NONE;
    v.window_rounding=Rounding::same(14.);
    v.menu_rounding=Rounding::same(10.);
    v.extreme_bg_color=Color32::from_rgb(16,26,34);
    v.faint_bg_color=Color32::from_rgb(20,32,41);
    v.code_bg_color=SIDEBAR;
    v.hyperlink_color=ACCENT;
    v.selection.bg_fill=Color32::from_rgb(35,93,81);
    v.selection.stroke=Stroke::new(1.0,ACCENT);
    v.slider_trailing_fill=true;
    v.interact_cursor=Some(egui::CursorIcon::PointingHand);
    for (widget,fill,text) in [
        (&mut v.widgets.noninteractive,SURFACE,TEXT),
        (&mut v.widgets.inactive,Color32::from_rgb(32,57,65),TEXT),
        (&mut v.widgets.hovered,Color32::from_rgb(39,81,81),TEXT),
        (&mut v.widgets.active,Color32::from_rgb(33,98,87),TEXT),
        (&mut v.widgets.open,SURFACE_HOVER,TEXT),
    ] {
        widget.bg_fill=fill;
        widget.weak_bg_fill=fill;
        widget.bg_stroke=Stroke::NONE;
        widget.fg_stroke=Stroke::new(1.5,text);
        widget.rounding=Rounding::same(9.);
        widget.expansion=0.;
    }
    style.visuals=v;
    ctx.set_style(style);
}

#[cfg(test)]
mod tests{
    #[test]fn no_button_outlines(){
        let ctx=eframe::egui::Context::default();
        super::apply(&ctx);
        let style=ctx.style();
        assert_eq!(style.visuals.widgets.inactive.bg_stroke.width,0.0);
        assert_eq!(style.visuals.widgets.hovered.bg_stroke.width,0.0);
        assert_eq!(style.visuals.widgets.active.bg_stroke.width,0.0);
    }
}
