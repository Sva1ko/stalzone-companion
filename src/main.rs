#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use egui::{Color32,FontId,Align2,Pos2,Rect,Stroke,Vec2,Rounding};
use serde::{Deserialize,Serialize};
use std::{path::PathBuf,sync::{mpsc,atomic::Ordering}};
mod voice;
mod catalog;
mod wallpaper;
mod desktop;
mod maps;
mod theme;

#[derive(Clone,Copy,PartialEq,Eq)]
enum Page { Home, Assistant, Calculator, Auction, Maps, Guide, Settings }
impl Page {
    fn title(self)->&'static str{match self{Self::Home=>"Обзор",Self::Assistant=>"Помощник",Self::Calculator=>"Делёж лута",Self::Auction=>"Аукцион",Self::Maps=>"Карты",Self::Guide=>"Энциклопедия",Self::Settings=>"Настройки"}}
    fn color(self)->Color32{let (r,g,b)=match self{Self::Home=>(75,195,244),Self::Assistant=>(99,231,173),Self::Calculator=>(255,179,73),Self::Auction=>(254,209,94),Self::Maps=>(108,200,130),Self::Guide=>(190,153,243),Self::Settings=>(146,187,220)};Color32::from_rgb(r,g,b)}
}
#[derive(Clone,Serialize,Deserialize)]
#[serde(default)]
struct Config { name:String, female:bool, volume:f32, sensitivity:f32, hotkey:String, animation:bool, wallpaper:String }
impl Default for Config{
    fn default()->Self{Self{name:"Василий".into(),female:false,volume:0.8,sensitivity:0.5,hotkey:"Alt+V".into(),animation:true,wallpaper:String::new()}}
}
impl Config{
    fn load(dir:&std::path::Path)->Self{std::fs::read(dir.join("settings.json")).ok().and_then(|b|serde_json::from_slice(&b).ok()).unwrap_or_default()}
    fn save(&self,dir:&std::path::Path)->Result<(),String>{
        std::fs::create_dir_all(dir).map_err(|e|e.to_string())?;
        let bytes=serde_json::to_vec_pretty(self).map_err(|e|e.to_string())?;
        std::fs::write(dir.join("settings.json"),bytes).map_err(|e|e.to_string())
    }
    fn voice(&self)->voice::VoiceSettings{voice::VoiceSettings{name:self.name.clone(),female:self.female,volume:self.volume,sensitivity:self.sensitivity}}
}
fn app_dir()->PathBuf{std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("STALZONE Companion")}
fn grouped(n:u64)->String{
    let s=n.to_string();let mut result=String::new();
    for(i,c)in s.chars().enumerate(){if i>0&&(s.len()-i)%3==0{result.push(' ');}result.push(c);}
    result
}
struct App {
    page:Page,dir:PathBuf,config:Config,draft:Config,settings_status:String,
    amount:String,players:String,command:String,reply:String,transcript:String,status:String,
    voice_rx:Option<mpsc::Receiver<voice::VoiceEvent>>,session:Option<voice::Session>,hands_free:bool,
    catalog:catalog::Catalog,maps:maps::MapBoard,wallpaper:wallpaper::Wallpaper,desktop:desktop::Desktop,hidden:bool,
}
impl App{
    fn new(ctx:&egui::Context)->Self{
        let dir=app_dir();
        let config=Config::load(&dir);
        let mut desktop=desktop::Desktop::new(ctx);
        let settings_status=desktop.register(&config.hotkey).err().or_else(|| desktop.error.clone()).unwrap_or_default();
        Self{page:Page::Home,config:config.clone(),draft:config,settings_status,amount:"150000".into(),players:"3".into(),
            command:String::new(),reply:String::new(),transcript:String::new(),status:"Микрофон выключен".into(),
            voice_rx:None,session:None,hands_free:false,catalog:catalog::Catalog::new(dir.join("catalog")),maps:maps::MapBoard::default(),dir,
            wallpaper:wallpaper::Wallpaper::default(),desktop,hidden:false}
    }
    fn start(&mut self,ctx:&egui::Context,hands_free:bool){
        if let Some(session)=&self.session{
            if !session.stop.load(Ordering::Relaxed){session.force.store(true,Ordering::Relaxed);self.status="Слушаю следующую команду…".into();}
            return;
        }
        if self.voice_rx.is_some(){return;}
        let(tx,rx)=mpsc::channel();
        self.voice_rx=Some(rx);
        self.session=Some(voice::launch(self.config.voice(),hands_free,tx,ctx.clone()));
        self.hands_free=hands_free;self.status="Запуск микрофона…".into();
    }
    fn stop(&mut self){
        if let Some(session)=&self.session{session.stop.store(true,Ordering::Relaxed);self.status="Останавливаю микрофон…".into();}
    }
    fn toggle(&mut self,ctx:&egui::Context){
        if self.session.is_some(){self.stop();}else{self.start(ctx,true);}
    }
    fn apply_intent(&mut self,intent:voice::VoiceIntent,reply:String){
        self.reply=reply;
        if let voice::VoiceIntent::SplitLoot{amount,players}=intent{
            self.amount=amount.to_string(); self.players=players.to_string();
        }
    }
    fn events(&mut self,ctx:&egui::Context){
        while let Some(event)=self.desktop.poll(){match event{
            desktop::Event::Show=>{self.hidden=false;ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));ctx.send_viewport_cmd(egui::ViewportCommand::Focus);}
            desktop::Event::ToggleMic=>self.toggle(ctx),
            desktop::Event::Exit=>{self.stop();ctx.send_viewport_cmd(egui::ViewportCommand::Close);}
            desktop::Event::Hotkey=>self.start(ctx,false),
        }}
        let events:Vec<_>=self.voice_rx.as_ref().map(|r|r.try_iter().collect()).unwrap_or_default();
        for event in events{match event{
            voice::VoiceEvent::Status(s)=>self.status=s,
            voice::VoiceEvent::Heard(s)=>self.transcript=s,
            voice::VoiceEvent::Reply(intent,reply)=>self.apply_intent(intent,reply),
            voice::VoiceEvent::Error(s)=>{self.status=s.clone();self.reply=format!("{} \n{}",self.reply,s);}
            voice::VoiceEvent::Stopped=>{self.session=None;self.voice_rx=None;self.hands_free=false;if !self.status.starts_with("Не удалось")&&!self.status.starts_with("Нет доступа"){self.status="Микрофон выключен".into();}}
        }}
    }
    fn hide(&mut self,ctx:&egui::Context){
        self.wallpaper.unload();
        if self.desktop.can_hide(){self.hidden=true;ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));}
        else{ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));}
    }
    fn settings(&mut self,ui:&mut egui::Ui){
        ui.heading("Голосовой помощник");
        ui.label("Имя вызова (1–3 слова)");
        ui.add(egui::TextEdit::singleline(&mut self.draft.name).hint_text("Василий").desired_width(240.));
        ui.horizontal(|ui|{
            ui.label("Голос");ui.selectable_value(&mut self.draft.female,false,"Мужской");ui.selectable_value(&mut self.draft.female,true,"Женский");
        });
        ui.add(egui::Slider::new(&mut self.draft.volume,0.0..=1.0).text("Громкость"));
        ui.add(egui::Slider::new(&mut self.draft.sensitivity,0.0..=1.0).text("Чувствительность микрофона"));
        ui.horizontal(|ui|{
            if ui.add_enabled(self.voice_rx.is_none(),egui::Button::new("Проверить голос")).clicked(){
                let settings=self.draft.voice();let ctx=ui.ctx().clone();let(tx,rx)=mpsc::channel();self.voice_rx=Some(rx);
                std::thread::spawn(move||{
                    if let Err(e)=voice::speak("Привет! Голосовой помощник готов к работе.",&settings){let _=tx.send(voice::VoiceEvent::Error(e));}
                    let _=tx.send(voice::VoiceEvent::Stopped);ctx.request_repaint();
                });
            }
            if ui.add_enabled(self.voice_rx.is_none(),egui::Button::new("Проверить микрофон")).clicked(){self.start(ui.ctx(),false);}
        });
        ui.separator();ui.heading("Глобальная клавиша");
        ui.label("Сочетание работает и при свёрнутом приложении. Примеры: Ctrl+Q, Alt+V, F8.");
        ui.add(egui::TextEdit::singleline(&mut self.draft.hotkey).desired_width(220.));
        ui.separator();ui.heading("Фон приложения");
        ui.checkbox(&mut self.draft.animation,"Анимировать пользовательский GIF");
        ui.label("PNG / JPG / GIF до 32 МБ. Для GIF используется максимум 60 кадров. При сворачивании фон выгружается.");
        ui.horizontal(|ui|{
            if ui.button("Выбрать свой фон").clicked(){
                #[cfg(windows)]
                if let Some(path)=rfd::FileDialog::new().add_filter("Файлы фона",&["png","jpg","jpeg","gif"]).pick_file(){
                    match wallpaper::import(&path,&self.dir){Ok(p)=>{self.draft.wallpaper=p;self.settings_status="Фон выбран. Нажми «Сохранить».".into();},Err(e)=>self.settings_status=e}
                }
            }
            if ui.button("Стандартный фон").clicked(){self.draft.wallpaper.clear();}
        });
        ui.add_space(12.);
        if ui.button(egui::RichText::new("Сохранить настройки").strong()).clicked(){
            self.draft.name=self.draft.name.trim().to_owned();
            let parts=self.draft.name.split_whitespace().count();
            if parts==0||parts>3||self.draft.name.chars().count()>36||!self.draft.name.chars().all(|c|c.is_alphabetic()||c.is_whitespace()){
                self.settings_status="Имя: от одного до трёх слов, только буквы.".into();
            }else if let Err(e)=self.desktop.register(self.draft.hotkey.trim()){self.settings_status=e;}
            else if let Err(e)=self.draft.save(&self.dir){self.settings_status=format!("Не удалось сохранить: {e}");}
            else {
                self.wallpaper.unload();
                self.config=self.draft.clone();
                self.settings_status="Настройки сохранены. Изменения голоса и имени применяются при следующем запуске микрофона.".into();
            }
        }
        if !self.settings_status.is_empty(){ui.label(&self.settings_status);}
        if let Some(error)=&self.wallpaper.error{ui.colored_label(Color32::LIGHT_RED,error);}
    }
    fn assistant(&mut self,ui:&mut egui::Ui){
        ui.heading(format!("{} — голосовой помощник",self.config.name));
        ui.label("Работает локально. Голосовые записи не отправляются через интернет.");
        ui.add_space(16.);
        egui::Frame::none().fill(Color32::from_rgba_unmultiplied(17,35,40,245)).rounding(Rounding::same(18.)).inner_margin(18.).show(ui,|ui|{
            ui.heading(egui::RichText::new(&self.status).color(Page::Assistant.color()));
            ui.horizontal_wrapped(|ui|{
                if ui.button("Сказать команду").clicked(){self.start(ui.ctx(),false);}
                if ui.add_enabled(self.session.is_none(),egui::Button::new("Слушать по имени")).clicked(){self.start(ui.ctx(),true);}
                if ui.add_enabled(self.session.is_some(),egui::Button::new("Выключить микрофон")).clicked(){self.stop();}
            });
            ui.label(format!("Горячая клавиша: {}  •  {}",self.config.hotkey,if self.hands_free{"ожидание имени"}else{"ручной вызов"}));
        });
        ui.add_space(14.);
        ui.label(format!("Пример: «{}, подели три миллиона на троих».",self.config.name));
        if !self.transcript.is_empty(){ui.label(egui::RichText::new("Распознано").small());ui.label(&self.transcript);}
        if !self.reply.is_empty(){ui.label(egui::RichText::new("Ответ").color(Page::Assistant.color()).strong());ui.label(&self.reply);}
        ui.separator();
        ui.label("Текстовая команда");
        ui.horizontal(|ui|{
            ui.add(egui::TextEdit::singleline(&mut self.command).desired_width(340.).hint_text("Раздели три миллиона на троих"));
            if ui.button("Выполнить").clicked(){
                let intent=voice::parse_intent(&self.command);let reply=voice::spoken_reply(&intent);self.apply_intent(intent,reply);
            }
        });
    }
    fn calculator(&mut self,ui:&mut egui::Ui){
        ui.heading("Делёж выручки");
        egui::Frame::none().fill(theme::SURFACE).rounding(18.).inner_margin(22.).show(ui,|ui|{
            ui.label("Общая сумма продажи");
            ui.add(egui::TextEdit::singleline(&mut self.amount).desired_width(260.));
            ui.label("Количество игроков (1–20)");
            ui.add(egui::TextEdit::singleline(&mut self.players).desired_width(120.));
            let amount=self.amount.replace(' ',"").trim().parse::<u64>();
            let count=self.players.trim().parse::<u64>();
            match(amount,count){
                (Ok(total),Ok(n))if(1..=20).contains(&n)=>{
                    ui.add_space(12.);
                    ui.label(egui::RichText::new(grouped(total/n)).size(38.).color(Page::Calculator.color()).strong());
                    ui.label(format!("На каждого • остаток {}",grouped(total%n)));
                }
                _=>{ui.colored_label(Color32::LIGHT_RED,"Введите целую сумму и количество от 1 до 20");}
            }
        });
    }
    fn home(&mut self,ui:&mut egui::Ui){
        ui.heading(egui::RichText::new("Инструменты Зоны").size(30.).strong());
        ui.label(egui::RichText::new("Всё необходимое для игры — в одном месте").color(theme::MUTED));
        ui.add_space(16.);
        let sections=[
            (Page::Assistant,"Голос и быстрые команды"),
            (Page::Calculator,"Делёж денег в отряде"),
            (Page::Guide,"Предметы и характеристики"),
            (Page::Auction,"Поиск и мониторинг цен"),
            (Page::Maps,"Карты и личные метки"),
            (Page::Settings,"Внешний вид и управление"),
        ];
        ui.columns(2,|cols|{
            for (row,pair) in sections.chunks(2).enumerate(){
                for (col,(page,desc)) in pair.iter().enumerate(){
                    if row>0 {cols[col].add_space(12.);}
                    if overview_card(&mut cols[col],*page,desc) {self.page=*page;}
                }
            }
        });
    }
}
impl eframe::App for App{
    fn update(&mut self,ctx:&egui::Context,_:&mut eframe::Frame){
        self.events(ctx);
        if self.hidden || ctx.input(|i|i.viewport().minimized.unwrap_or(false)){
            self.wallpaper.unload();
            ctx.request_repaint_after(std::time::Duration::from_millis(300));
            return;
        }
        egui::SidePanel::left("nav").exact_width(224.).frame(egui::Frame::none().fill(theme::SIDEBAR).inner_margin(18.)).show(ctx,|ui|{
            ui.heading(egui::RichText::new("STALZONE").size(24.).color(theme::ACCENT).strong());
            ui.label(egui::RichText::new("Companion").size(13.).color(theme::MUTED));
            ui.add_space(34.);
            for page in [Page::Home,Page::Assistant,Page::Calculator,Page::Auction,Page::Maps,Page::Guide]{
                if nav(ui,page,self.page==page){self.page=page;}
            }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min),|ui|{
                if nav(ui,Page::Settings,self.page==Page::Settings){self.page=Page::Settings;}
                ui.add_space(8.);ui.label(egui::RichText::new("v0.2.2 · RU").small().color(theme::MUTED));
            });
        });
        egui::CentralPanel::default().frame(egui::Frame::none().fill(theme::BACKGROUND).inner_margin(24.)).show(ctx,|ui|{
            self.wallpaper.paint(ui,&self.config.wallpaper,self.config.animation);
            ui.horizontal(|ui|{
                ui.heading(egui::RichText::new(self.page.title()).size(20.).color(self.page.color()));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                    if ui.add(egui::Button::new("Свернуть в трей").frame(false)).clicked(){self.hide(ctx);}
                    ui.label(egui::RichText::new(if self.session.is_some(){"● Микрофон включён"}else{"○ Микрофон выключен"}).small().color(if self.session.is_some(){Page::Assistant.color()}else{Color32::LIGHT_GRAY}));
                });
            });
            ui.add_space(16.);
            if self.page == Page::Maps { self.maps.ui(ui); } else {
            egui::ScrollArea::vertical().id_salt("content").show(ui,|ui|match self.page{
                Page::Home=>self.home(ui),
                Page::Assistant=>self.assistant(ui),
                Page::Calculator=>self.calculator(ui),
                Page::Auction=>self.catalog.show(ui,true),
                Page::Guide=>self.catalog.show(ui,false),
                Page::Maps=>{},
                Page::Settings=>self.settings(ui),
            }); }
        });
    }
}
fn overview_card(ui:&mut egui::Ui,page:Page,desc:&str)->bool{
    let (rect,response)=ui.allocate_exact_size(Vec2::new(ui.available_width(),136.),egui::Sense::click());
    let hover=ui.ctx().animate_bool(response.id,response.hovered()||response.has_focus());
    let p=ui.painter();
    let fill=theme::blend(theme::SURFACE,theme::SURFACE_HOVER,hover);
    p.rect_filled(rect,Rounding::same(16.),fill);
    let r=Rect::from_min_size(rect.min+Vec2::new(17.,15.),Vec2::splat(35.));
    icon(p,page,r,hover);
    p.text(rect.min+Vec2::new(18.,65.),Align2::LEFT_CENTER,page.title(),FontId::proportional(21.),theme::TEXT);
    p.text(rect.min+Vec2::new(18.,100.),Align2::LEFT_CENTER,desc,FontId::proportional(13.),theme::MUTED);
    let x=rect.right()-24.;let y=rect.top()+27.;
    let arrow=Stroke::new(1.7,if response.hovered(){page.color()}else{theme::MUTED});
    p.line_segment([Pos2::new(x-8.,y),Pos2::new(x+6.,y)],arrow);
    p.line_segment([Pos2::new(x+1.,y-5.),Pos2::new(x+6.,y)],arrow);
    p.line_segment([Pos2::new(x+1.,y+5.),Pos2::new(x+6.,y)],arrow);
    if response.hovered(){ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);}
    response.clicked()
}
fn nav(ui:&mut egui::Ui,page:Page,selected:bool)->bool{
    let (rect,response)=ui.allocate_exact_size(Vec2::new(ui.available_width(),47.),egui::Sense::click());
    let hover=ui.ctx().animate_bool(response.id,response.hovered()||selected||response.has_focus());
    let p=ui.painter();
    let bg=if selected{Color32::from_rgb(25,58,57)}else{theme::blend(theme::SIDEBAR,theme::SURFACE_HOVER,hover)};
    p.rect_filled(rect,Rounding::same(11.),bg);
    if selected{
        p.rect_filled(Rect::from_min_size(rect.min+Vec2::new(0.,11.),Vec2::new(3.,25.)),Rounding::same(2.),theme::ACCENT);
    }
    let r=Rect::from_center_size(Pos2::new(rect.left()+22.,rect.center().y),Vec2::splat(31.));
    icon(p,page,r,hover);
    p.text(Pos2::new(rect.left()+47.,rect.center().y),Align2::LEFT_CENTER,page.title(),FontId::proportional(14.),if selected||response.hovered(){theme::TEXT}else{theme::MUTED});
    if response.hovered(){ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);}
    response.clicked()
}
fn icon(p:&egui::Painter,page:Page,r:Rect,hover:f32){
    let c=page.color();let center=r.center();let s=r.width()/40.;
    p.rect_filled(r,Rounding::same(9.),Color32::from_rgba_unmultiplied(c.r(),c.g(),c.b(),(18.+hover*18.) as u8));
    let point=|x:f32,y:f32|center+Vec2::new(x*s,y*s);
    let stroke=Stroke::new(2.*s,c);
    let line=|a:(f32,f32),b:(f32,f32)|{p.line_segment([point(a.0,a.1),point(b.0,b.1)],stroke);};
    let box_at=|x:f32,y:f32,w:f32,h:f32|Rect::from_center_size(point(x,y),Vec2::new(w*s,h*s));
    match page{
        Page::Home=>{p.circle_stroke(center,12.*s,stroke);p.circle_stroke(center,6.*s,stroke);line((0.,-13.),(0.,13.));line((-13.,0.),(13.,0.));p.circle_filled(point(5.,-6.),2.5*s,c);}
        Page::Assistant=>{p.rect_filled(box_at(0.,-4.,10.,15.),Rounding::same(5.),c);p.circle_stroke(point(0.,-1.),10.*s,stroke);line((0.,9.),(0.,15.));line((-6.,15.),(6.,15.));}
        Page::Calculator=>{p.rect_stroke(box_at(0.,3.,21.,21.),Rounding::same(5.),stroke);p.rect_stroke(box_at(0.,-10.,10.,6.),Rounding::same(3.),stroke);p.circle_filled(point(0.,3.),5.*s,c);line((-7.,11.),(7.,11.));}
        Page::Auction=>{p.rect_filled(box_at(0.,-8.,26.,7.),Rounding::same(2.),c);line((-12.,-5.),(-12.,10.));line((12.,-5.),(12.,10.));p.rect_filled(box_at(0.,10.,26.,5.),Rounding::same(2.),c);p.circle_stroke(point(-4.,3.),4.*s,stroke);p.circle_stroke(point(5.,3.),4.*s,stroke);}
        Page::Maps=>{p.rect_stroke(box_at(0.,0.,24.,23.),Rounding::same(4.),stroke);line((-4.,-10.),(-4.,10.));line((4.,-10.),(4.,10.));p.circle_filled(point(7.,-4.),5.*s,c);line((7.,0.),(7.,5.));}
        Page::Guide=>{p.rect_stroke(box_at(0.,0.,24.,23.),Rounding::same(3.),stroke);line((0.,-10.),(0.,10.));for y in [-5.,0.,5.]{line((-9.,y),(-3.,y));line((3.,y),(9.,y));}}
        Page::Settings=>{p.circle_stroke(center,9.*s,stroke);p.circle_filled(center,3.*s,c);for i in 0..8{let a=i as f32*std::f32::consts::TAU/8.;line((a.cos()*10.,a.sin()*10.),(a.cos()*14.,a.sin()*14.));}}
    }
}
fn main()->eframe::Result<()>{
    if std::env::args().nth(1).as_deref()==Some("--voice-worker") { std::process::exit(voice::worker_entry()); }
    if std::env::args().nth(1).as_deref()==Some("--voice-smoke") {
        std::process::exit(if voice::smoke_test().is_ok(){0}else{2});
    }
    let options=eframe::NativeOptions{viewport:egui::ViewportBuilder::default().with_title("STALZONE Companion").with_inner_size([1180.,760.]).with_min_inner_size([930.,650.]),..Default::default()};
    eframe::run_native("STALZONE Companion",options,Box::new(|cc|{theme::apply(&cc.egui_ctx);Ok(Box::new(App::new(&cc.egui_ctx)))}))
}
