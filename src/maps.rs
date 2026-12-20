use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{fs, path::{Path, PathBuf}};

const DEFAULT_LOCATIONS: &[&str] = &["Северная Зона","Южная Зона","Дикий Север","Могильник","Любеч-3","Лабиринт"];
const KINDS: &[(&str, egui::Color32)] = &[
    ("Заметка",egui::Color32::from_rgb(125,190,255)),
    ("Добыча",egui::Color32::from_rgb(118,222,144)),
    ("Опасность",egui::Color32::from_rgb(242,100,95)),
    ("Маршрут",egui::Color32::from_rgb(247,195,89)),
];

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Marker {
    label: String,
    kind: String,
    x: f32,
    y: f32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
struct Location {
    name: String,
    #[serde(default)]
    markers: Vec<Marker>,
}
fn default_locations() -> Vec<Location> {
    DEFAULT_LOCATIONS.iter().map(|name| Location { name: (*name).into(), markers: Vec::new() }).collect()
}
fn data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("XDG_DATA_HOME"))
        .map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(std::env::temp_dir).join("STALZONE Companion").join("maps")
}
fn to_relative(rect: egui::Rect, point: egui::Pos2) -> Option<(f32, f32)> {
    if !rect.contains(point) || rect.width() <= 0.0 || rect.height() <= 0.0 { return None; }
    Some(((point.x - rect.min.x) / rect.width(), (point.y - rect.min.y) / rect.height()))
}
fn to_screen(rect: egui::Rect, x: f32, y: f32) -> egui::Pos2 {
    egui::pos2(rect.min.x + x*rect.width(), rect.min.y + y*rect.height())
}
fn load_locations(path: &Path) -> Result<Vec<Location>, String> {
    if !path.exists() { return Ok(default_locations()); }
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let mut list: Vec<Location> = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    if list.is_empty() { return Ok(default_locations()); }
    for location in &mut list {
        location.markers.retain(|p| p.x.is_finite() && p.y.is_finite() && (0.0..=1.0).contains(&p.x) && (0.0..=1.0).contains(&p.y));
    }
    Ok(list)
}

pub struct MapBoard {
    directory: PathBuf,
    locations: Vec<Location>,
    selected: usize,
    loaded_index: Option<usize>,
    texture: Option<egui::TextureHandle>,
    zoom: f32,
    offset: egui::Vec2,
    new_location: String,
    label: String,
    kind: usize,
    add_mode: bool,
    visible: [bool; 4],
    status: String,
}
impl Default for MapBoard {
    fn default() -> Self {
        let directory = data_dir();
        let (locations,status) = match load_locations(&directory.join("markers.json")) {
            Ok(locations) => (locations,String::new()),
            Err(e) => (default_locations(),format!("Не удалось прочитать сохранённые метки: {e}")),
        };
        Self { directory, locations, selected: 0, loaded_index: None, texture: None, zoom: 1.0, offset: egui::Vec2::ZERO, new_location: String::new(), label: String::new(), kind: 0, add_mode: false, visible: [true;4], status }
    }
}
impl MapBoard {
    fn image_path(&self) -> PathBuf { self.directory.join(format!("location-{}.png", self.selected)) }
    fn save(&mut self) {
        let result = (|| -> Result<(), String> {
            fs::create_dir_all(&self.directory).map_err(|e| e.to_string())?;
            let bytes = serde_json::to_vec_pretty(&self.locations).map_err(|e| e.to_string())?;
            let tmp = self.directory.join("markers.json.tmp");
            fs::write(&tmp,bytes).map_err(|e| e.to_string())?;
            fs::rename(&tmp,self.directory.join("markers.json")).map_err(|e| e.to_string())
        })();
        self.status = match result { Ok(()) => "Метки сохранены локально.".into(), Err(e) => format!("Не удалось сохранить: {e}") };
    }
    fn load_texture(&mut self, ctx: &egui::Context) {
        self.loaded_index = Some(self.selected);
        let path = self.image_path();
        self.texture = None;
        if !path.exists() { return; }
        match image::open(&path) {
            Ok(im) => {
                let max_size = ctx.input(|i| i.max_texture_side).clamp(256,4096) as u32;
                let rgba = im.thumbnail(max_size,max_size).to_rgba8();
                let color = egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize,rgba.height() as usize],rgba.as_raw());
                self.texture = Some(ctx.load_texture(format!("map-{}",self.selected),color,egui::TextureOptions::LINEAR));
            }
            Err(e) => self.status = format!("Не удалось открыть карту: {e}"),
        }
    }
    #[cfg(windows)]
    fn import(&mut self, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new().add_filter("Изображение карты", &["png","jpg","jpeg"]).pick_file() else { return; };
        let result = (|| -> Result<(),String> {
            let size = fs::metadata(&path).map_err(|e| e.to_string())?.len();
            if size > 64*1024*1024 { return Err("Размер файла превышает 64 МБ".into()); }
            let reader = image::ImageReader::open(&path).map_err(|e|e.to_string())?.with_guessed_format().map_err(|e|e.to_string())?;
            let (w,h) = reader.into_dimensions().map_err(|e|e.to_string())?;
            if u64::from(w)*u64::from(h) > 100_000_000 { return Err("Слишком большое разрешение изображения".into()); }
            let im = image::open(path).map_err(|e| e.to_string())?;
            fs::create_dir_all(&self.directory).map_err(|e| e.to_string())?;
            let im = im.thumbnail(4096,4096);
            im.save(self.image_path()).map_err(|e| e.to_string())?;
            Ok(())
        })();
        match result {
            Ok(()) => { self.load_texture(ctx); self.zoom = 1.0; self.offset = egui::Vec2::ZERO; self.status = "Изображение импортировано. Координаты меток относительные.".into(); }
            Err(e) => self.status = format!("Не удалось импортировать: {e}"),
        }
    }
    #[cfg(not(windows))]
    fn import(&mut self, _ctx: &egui::Context) { self.status = "Импорт доступен в Windows-сборке.".into(); }
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("Карты и собственные метки");
        ui.horizontal_wrapped(|ui| {
            ui.hyperlink_to("Публичная карта STALZONE WIKI","https://stalzone.wiki/maps");
            ui.hyperlink_to("SC Tools: карты и точки интереса","https://sctools.tech/maps");
        });
        ui.small("Публичные карты открываются в браузере. Внутреннее поле работает с твоим изображением, без вымышленных координат.");
        ui.horizontal_wrapped(|ui| {
            let old = self.selected;
            egui::ComboBox::from_id_salt("map_location").selected_text(&self.locations[self.selected].name).show_ui(ui,|ui| {
                for (idx,location) in self.locations.iter().enumerate() { ui.selectable_value(&mut self.selected,idx,&location.name); }
            });
            if old != self.selected { self.zoom = 1.0; self.offset = egui::Vec2::ZERO; }
            if ui.button("Импорт PNG/JPG").clicked() { self.import(ui.ctx()); }
            ui.add(egui::Slider::new(&mut self.zoom,0.5..=5.0).text("Масштаб").logarithmic(true));
            if ui.button("Сброс").clicked() { self.zoom = 1.0; self.offset = egui::Vec2::ZERO; }
        });
        if self.loaded_index != Some(self.selected) { self.load_texture(ui.ctx()); }
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.new_location).hint_text("Новая локация").desired_width(150.0));
            if ui.button("Добавить локацию").clicked() {
                let name = self.new_location.trim();
                if !name.is_empty() && !self.locations.iter().any(|l| l.name.eq_ignore_ascii_case(name)) {
                    self.locations.push(Location {name:name.into(),markers:Vec::new()});
                    self.selected = self.locations.len()-1;
                    self.new_location.clear();
                    self.zoom = 1.0; self.offset = egui::Vec2::ZERO;
                    self.save();
                    self.load_texture(ui.ctx());
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.add_mode,false,"Перемещать");
            ui.selectable_value(&mut self.add_mode,true,"Добавить метку");
            ui.add(egui::TextEdit::singleline(&mut self.label).hint_text("Название метки").desired_width(150.0));
            egui::ComboBox::from_id_salt("marker_kind").selected_text(KINDS[self.kind].0).show_ui(ui,|ui| {
                for (idx,(name,_)) in KINDS.iter().enumerate() { ui.selectable_value(&mut self.kind,idx,*name); }
            });
        });
        ui.horizontal_wrapped(|ui| { for (index,(name,_)) in KINDS.iter().enumerate() { ui.checkbox(&mut self.visible[index],*name); } });
        let height = (ui.available_height()-110.0).clamp(170.0,650.0);
        let (canvas,response) = ui.allocate_exact_size(egui::vec2(ui.available_width(),height),egui::Sense::click_and_drag());
        if response.dragged() && !self.add_mode { self.offset += response.drag_delta(); }
        let painter = ui.painter_at(canvas);
        painter.rect_filled(canvas,6.0,egui::Color32::from_rgb(26,35,41));
        let base_size = self.texture.as_ref().map(|tex| tex.size_vec2()).unwrap_or(egui::vec2(1000.0,650.0));
        let fit = (canvas.width()/base_size.x).min(canvas.height()/base_size.y);
        let map = egui::Rect::from_center_size(canvas.center()+self.offset, base_size*fit*self.zoom);
        if let Some(texture) = &self.texture {
            painter.image(texture.id(),map,egui::Rect::from_min_max(egui::pos2(0.0,0.0),egui::pos2(1.0,1.0)),egui::Color32::WHITE);
        } else {
            painter.rect_filled(map,0.0,egui::Color32::from_rgb(37,47,51));
            for i in 0..=10 {
                let t = i as f32/10.0;
                let stroke = egui::Stroke::new(1.0,egui::Color32::from_rgb(58,70,75));
                painter.line_segment([to_screen(map,t,0.0),to_screen(map,t,1.0)],stroke);
                painter.line_segment([to_screen(map,0.0,t),to_screen(map,1.0,t)],stroke);
            }
            painter.text(map.center(),egui::Align2::CENTER_CENTER,"Нет изображения карты — импортируй PNG/JPG",egui::FontId::proportional(14.0),egui::Color32::LIGHT_GRAY);
        }
        let loc = &self.locations[self.selected];
        for marker in &loc.markers {
            let kind = KINDS.iter().position(|(name,_)| *name == marker.kind.as_str()).unwrap_or(0);
            if !self.visible[kind] { continue; }
            let point = to_screen(map,marker.x,marker.y);
            painter.circle_filled(point,6.0,KINDS[kind].1);
            painter.circle_stroke(point,6.0,egui::Stroke::new(1.5,egui::Color32::BLACK));
            painter.text(point+egui::vec2(9.0,0.0),egui::Align2::LEFT_CENTER,&marker.label,egui::FontId::proportional(12.0),egui::Color32::WHITE);
        }
        if self.add_mode && response.clicked() {
            if let Some((x,y)) = response.interact_pointer_pos().and_then(|pos|to_relative(map,pos)) {
                let label = if self.label.trim().is_empty() { format!("Метка {}",self.locations[self.selected].markers.len()+1) } else {self.label.trim().to_owned()};
                self.locations[self.selected].markers.push(Marker {label,kind:KINDS[self.kind].0.into(),x,y});
                self.save();
            }
        }
        let mut delete = None;
        egui::ScrollArea::vertical().id_salt("map_marker_list").max_height(90.0).show(ui,|ui| {
            for (index,marker) in self.locations[self.selected].markers.iter().enumerate() {
                ui.horizontal(|ui| { ui.label(format!("{} · {}",marker.kind,marker.label)); if ui.small_button("Удалить").clicked() { delete=Some(index); } });
            }
        });
        if let Some(index) = delete { self.locations[self.selected].markers.remove(index); self.save(); }
        if !self.status.is_empty() { ui.small(&self.status); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn coordinate_roundtrip() {
        let rect=egui::Rect::from_min_size(egui::pos2(20.0,30.0),egui::vec2(200.0,100.0));
        let pt=to_screen(rect,0.25,0.75);
        assert_eq!(to_relative(rect,pt),Some((0.25,0.75)));
        assert_eq!(to_relative(rect,egui::pos2(0.0,0.0)),None);
    }
    #[test] fn marker_data_roundtrip() {
        let mut loc=default_locations();
        loc[0].markers.push(Marker {label:"Тайник".into(),kind:"Добыча".into(),x:0.25,y:0.5});
        let decoded: Vec<Location>=serde_json::from_slice(&serde_json::to_vec(&loc).unwrap()).unwrap();
        assert_eq!(decoded[0].markers[0].label,"Тайник");
        assert_eq!(decoded[0].markers[0].x,0.25);
    }
}
