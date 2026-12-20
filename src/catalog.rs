use eframe::egui;
use serde::Deserialize;
use serde_json::Value;
use std::{collections::HashMap, io::Read, path::{Path, PathBuf}, sync::mpsc};
const BASE: &str = "https://raw.githubusercontent.com/EXBO-Studio/stalzone-database/main/ru";
const LIMIT: usize = 8 * 1024 * 1024;

#[derive(Clone, Deserialize)]
struct Record { data: String, icon: String, name: Value, #[serde(default)] color: String }
impl Record {
    fn title(&self) -> String { local(&self.name).unwrap_or_else(||self.id().into()) }
    fn id(&self) -> &str { self.data.rsplit('/').next().unwrap_or("").trim_end_matches(".json") }
    fn group(&self) -> &str { self.data.trim_start_matches("/items/").split('/').next().unwrap_or("") }
}
fn local(v: &Value) -> Option<String> {
    v.as_str().map(str::to_owned)
        .or_else(||v.pointer("/lines/ru").and_then(Value::as_str).map(str::to_owned))
        .or_else(||v.get("text").and_then(Value::as_str).map(str::to_owned))
        .or_else(||v.get("ru").and_then(Value::as_str).map(str::to_owned))
        .or_else(||v.as_f64().map(|n|n.to_string()))
}
fn fetch(path: &str) -> Result<Vec<u8>, String> {
    if !path.starts_with('/') || path.contains("..") || !path.chars().all(|c|c.is_ascii_alphanumeric() || "/._-".contains(c)) {
        return Err("Недопустимый путь каталога".into());
    }
    let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(15)).build();
    let mut reader = agent.get(&format!("{BASE}{path}")).call().map_err(|e|format!("База EXBO недоступна: {e}"))?.into_reader().take((LIMIT+1) as u64);
    let mut bytes=Vec::new();
    reader.read_to_end(&mut bytes).map_err(|e|e.to_string())?;
    if bytes.len()>LIMIT { return Err("Файл базы слишком большой".into()); }
    Ok(bytes)
}
fn cache_name(path: &str) -> String { path.as_bytes().iter().map(|b|format!("{b:02x}")).collect::<Vec<_>>().join("") }
fn cached(dir: &Path, path: &str) -> Result<Vec<u8>,String> {
    let file = dir.join(cache_name(path));
    if let Ok(bytes)=std::fs::read(&file) { if bytes.len()<=LIMIT { return Ok(bytes); } }
    let bytes=fetch(path)?;
    let _=std::fs::create_dir_all(dir);
    let _=std::fs::write(file,&bytes);
    Ok(bytes)
}
fn parse_listing(bytes: &[u8]) -> Result<Vec<Record>,String> {
    let mut records: Vec<Record>=serde_json::from_slice(bytes).map_err(|e| format!("Некорректная база EXBO: {e}"))?;
    records.retain(|r|r.data.starts_with("/items/") && !r.data.contains("..") && !r.id().is_empty());
    records.sort_by_key(|r|r.title().to_lowercase());
    if records.is_empty() { return Err("В каталоге нет предметов".into()); }
    Ok(records)
}
fn characteristics(v: &Value, out: &mut Vec<(String,String)>) {
    if let Some(array)=v.as_array() {
        for child in array { characteristics(child,out); }
    } else if let Some(obj)=v.as_object() {
        let label=obj.get("name").or_else(||obj.get("key")).and_then(local);
        let value=v.pointer("/formatted/value/ru").and_then(local)
            .or_else(||obj.get("value").and_then(local));
        if let (Some(k),Some(val))=(label,value) { if !k.is_empty()&&!val.is_empty() {out.push((k,val));} }
        else {
            if let Some(text)=obj.get("text").and_then(local) {
                if !text.is_empty() {out.push(("Описание".into(),text));}
            }
            for (key,child) in obj {
                if ["infoBlocks","elements","blocks","items","content","description"].contains(&key.as_str()) {characteristics(child,out);}
            }
        }
    }
}
struct Detail {
    stats: Vec<(String,String)>,
    image: Option<egui::TextureHandle>,
    warning: Option<String>,
}
enum Message {
    Listing(Result<Vec<Record>,String>),
    Item(String, Result<(Vec<(String,String)>,Option<egui::ColorImage>,Option<String>),String>),
}
pub struct Catalog {
    records: Vec<Record>, query: String, group: String, rank: String,
    selected: Option<String>, compare: Option<String>,
    details: HashMap<String,Detail>, errors: HashMap<String,String>, loading: Vec<String>,
    tx: mpsc::Sender<Message>, rx: mpsc::Receiver<Message>, status: String,
    dir: PathBuf, refreshing: bool,
}
impl Catalog {
    pub fn new(dir: PathBuf) -> Self {
        let (tx,rx)=mpsc::channel();
        let bundled=crate::voice::resource_root().join("data/listing.json");
        let records = std::fs::read(dir.join("listing.json")).ok().and_then(|b|parse_listing(&b).ok())
            .or_else(||std::fs::read(bundled).ok().and_then(|b|parse_listing(&b).ok())).unwrap_or_default();
        let status=if records.is_empty() {"Нажми «Обновить базу», чтобы загрузить каталог.".into()}else{format!("Загружено предметов: {}",records.len())};
        Self {records, query:String::new(),group:String::new(),rank:String::new(),
            selected:None,compare:None,details:HashMap::new(),errors:HashMap::new(),loading:Vec::new(),
            tx,rx,status,dir,refreshing:false}
    }
    pub fn refresh(&mut self, ctx: &egui::Context) {
        if self.refreshing {return;}
        self.refreshing=true;
        self.status="Обновляю официальный каталог RU…".into();
        let (tx,ctx,dir)=(self.tx.clone(),ctx.clone(),self.dir.clone());
        std::thread::spawn(move || {
            let result=fetch("/listing.json").and_then(|bytes|{
                let items=parse_listing(&bytes)?;
                let _=std::fs::create_dir_all(&dir);
                let _=std::fs::write(dir.join("listing.json"),bytes);
                Ok(items)
            });
            let _=tx.send(Message::Listing(result));ctx.request_repaint();
        });
    }
    fn select(&mut self, entry: &Record, ctx: &egui::Context) {
        self.selected=Some(entry.data.clone());
        if self.details.contains_key(&entry.data)||self.loading.contains(&entry.data){return;}
        self.errors.remove(&entry.data);
        self.loading.push(entry.data.clone());
        let (tx,ctx,dir,e)=(self.tx.clone(),ctx.clone(),self.dir.join("items"),entry.clone());
        std::thread::spawn(move || {
            let result=cached(&dir,&e.data).and_then(|bytes|{
                let v:Value=serde_json::from_slice(&bytes).map_err(|e|e.to_string())?;
                let mut stats=Vec::new();characteristics(&v,&mut stats);
                let img=cached(&dir,&e.icon).and_then(|b|image::load_from_memory(&b).map_err(|e|e.to_string()))
                    .map(|img|{
                        let img=img.thumbnail(512,512).to_rgba8();
                        egui::ColorImage::from_rgba_unmultiplied([img.width() as usize,img.height() as usize],img.as_raw())
                    });
                match img {Ok(img)=>Ok((stats,Some(img),None)),Err(e)=>Ok((stats,None,Some(e)))}
            });
            let _=tx.send(Message::Item(e.data,result));ctx.request_repaint();
        });
    }
    fn poll(&mut self,ctx:&egui::Context){
        while let Ok(message)=self.rx.try_recv(){
            match message {
                Message::Listing(result)=>{self.refreshing=false;match result {
                    Ok(r)=>{self.records=r;self.status=format!("Обновлено: {} предметов",self.records.len());}
                    Err(e)=>self.status=format!("{e}. Сохранённая база остаётся доступной."),
                }}
                Message::Item(key,result)=>{
                    self.loading.retain(|k|k!=&key);
                    match result{
                        Ok((stats,image,warning))=>{
                            let image=image.map(|i|ctx.load_texture(format!("item:{key}"),i,egui::TextureOptions::LINEAR));
                            self.details.insert(key,Detail{stats,image,warning});
                        }
                        Err(e)=>{self.errors.insert(key,e);}
                    }
                }
            }
        }
    }
    fn detail(&self,ui:&mut egui::Ui,key:&str){
        let Some(record)=self.records.iter().find(|r|r.data==key) else {return;};
        ui.heading(record.title());
        ui.label(format!("ID: {}  •  {}",record.id(),category_label(record.group())));
        if let Some(detail)=self.details.get(key){
            if let Some(tex)=&detail.image {
                let max=egui::vec2(260.,160.);
                let size=tex.size_vec2();let factor=(max.x/size.x).min(max.y/size.y).min(1.0);
                ui.image((tex.id(),size*factor));
            }
            if let Some(warning)=&detail.warning{ui.label(format!("Изображение недоступно: {warning}"));}
            ui.separator();
            if detail.stats.is_empty(){ui.label("Характеристики для предмета не опубликованы в распознанном формате.");}
            for (label,value) in &detail.stats {
                ui.label(egui::RichText::new(label).small().color(egui::Color32::LIGHT_GRAY));
                ui.label(value);
                ui.add_space(3.);
            }
        }else if let Some(error)=self.errors.get(key){ui.colored_label(egui::Color32::LIGHT_RED,error);}
        else{ui.spinner();ui.label("Загрузка карточки…");}
    }
    pub fn show(&mut self,ui:&mut egui::Ui,auction:bool){
        self.poll(ui.ctx());
        if auction {
            ui.label("Текущие цены EXBO пока недоступны. Здесь можно найти реальный предмет и перейти к внешнему мониторингу.");
            ui.hyperlink_to("Открыть STALCASH — внешний мониторинг", "https://stalcash.ru/");
            ui.add_space(8.);
        }
        ui.horizontal(|ui|{
            ui.add(egui::TextEdit::singleline(&mut self.query).hint_text("Поиск по названию или ID").desired_width(260.));
            if ui.add_enabled(!self.refreshing,egui::Button::new("Обновить базу")).clicked(){self.refresh(ui.ctx());}
        });
        ui.label(&self.status);
        ui.horizontal_wrapped(|ui|{
            for (k,v) in [("","Все"),("artefact","Артефакты"),("weapon","Оружие"),("armor","Броня"),("attachment","Обвесы"),("supply","Расходники"),("other","Прочее")]{
                ui.selectable_value(&mut self.group,k.into(),v);
            }
        });
        egui::ComboBox::from_label("Ранг").selected_text(if self.rank.is_empty(){"Все ранги"}else{self.rank.as_str()}).show_ui(ui,|ui|{
            for (k,v) in [("","Все ранги"),("RANK_MASTER","Мастер"),("RANK_VETERAN","Ветеран"),("RANK_STALKER","Сталкер"),("RANK_NEWBIE","Новичок"),("DEFAULT","Без ранга")]{
                ui.selectable_value(&mut self.rank,k.into(),v);
            }
        });
        let q=self.query.to_lowercase().replace('ё',"е");
        let results:Vec<&Record>=self.records.iter().filter(|r|{
            (self.group.is_empty()||r.group()==self.group||(self.group=="artefact"&&r.group()=="artifact"))
                &&(self.rank.is_empty()||self.rank==r.color)
                &&(q.is_empty()||r.title().to_lowercase().replace('ё',"е").contains(&q)||r.id().to_lowercase().contains(&q))
        }).collect();
        ui.label(format!("Найдено: {}",results.len()));
        let mut clicked=None;
        egui::ScrollArea::vertical().id_salt("catalog_list").max_height(240.).show_rows(ui,25.,results.len(),|ui,range|{
            for i in range{
                let record=results[i];
                let selected=self.selected.as_deref()==Some(record.data.as_str());
                if ui.selectable_label(selected,format!("{}  ·  {}",record.title(),category_label(record.group()))).clicked(){clicked=Some(record.clone());}
            }
        });
        drop(results);
        if let Some(entry)=clicked{self.select(&entry,ui.ctx());}
        if let Some(selected)=self.selected.clone(){
            ui.separator();
            ui.horizontal(|ui|{
                if ui.button("Закрепить для сравнения").clicked(){self.compare=Some(selected.clone());}
                if self.compare.is_some() && ui.button("Очистить сравнение").clicked(){self.compare=None;}
                if self.errors.contains_key(&selected)&&ui.button("Повторить загрузку").clicked(){
                    if let Some(entry)=self.records.iter().find(|r|r.data==selected).cloned(){self.select(&entry,ui.ctx());}
                }
            });
            if let Some(compare)=self.compare.as_deref().filter(|c|*c!=selected.as_str()){
                ui.columns(2,|cols|{self.detail(&mut cols[0],compare);self.detail(&mut cols[1],&selected);});
            }else{self.detail(ui,&selected);}
        }
    }
}
fn category_label(key:&str)->&str{match key{"artefact"|"artifact"=>"Артефакты","weapon"=>"Оружие","armor"=>"Броня","attachment"=>"Обвесы","supply"=>"Расходники","other"=>"Прочее",_=>key}}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn russian_translation_and_stats(){
        let value=serde_json::json!({"infoBlocks":[{"elements":[{"name":{"lines":{"ru":"Вес"}},"formatted":{"value":{"ru":"2 кг"}}}]}]});
        let mut stats=Vec::new();characteristics(&value,&mut stats);assert_eq!(stats,vec![("Вес".into(),"2 кг".into())]);
    }
}
