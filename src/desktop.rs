use eframe::egui;
use std::sync::mpsc::{self,Receiver};
#[derive(Clone,Copy,Debug)]pub enum Event{Show,ToggleMic,Exit,Hotkey}
#[cfg(windows)]
mod platform{
    use super::*;
    use global_hotkey::{GlobalHotKeyManager,GlobalHotKeyEvent,HotKeyState,hotkey::HotKey};
    use tray_icon::{TrayIcon,TrayIconBuilder,Icon,menu::{Menu,MenuItem,MenuEvent}};
    pub struct Desktop{
        manager:Option<GlobalHotKeyManager>,hotkey:Option<HotKey>,_tray:Option<TrayIcon>,
        pub error:Option<String>,rx:Receiver<Event>,
    }
    impl Desktop{
        pub fn new(ctx:&egui::Context)->Self{
            let(tx,rx)=mpsc::channel();
            let hotkey_tx=tx.clone();let hotkey_ctx=ctx.clone();
            std::thread::spawn(move||while let Ok(event)=GlobalHotKeyEvent::receiver().recv(){
                if event.state==HotKeyState::Pressed{
                    let _=hotkey_tx.send(Event::Hotkey); hotkey_ctx.request_repaint();
                }
            });
            let menu=Menu::new();
            let open=MenuItem::new("Открыть STALZONE Companion",true,None);
            let mic=MenuItem::new("Включить / выключить микрофон",true,None);
            let exit=MenuItem::new("Выйти",true,None);
            let ids=(open.id().clone(),mic.id().clone(),exit.id().clone());
            let _=menu.append(&open);let _=menu.append(&mic);let _=menu.append(&exit);
            let mut pixels=vec![0u8;32*32*4];
            for y in 0..32usize{for x in 0..32usize{
                let p=(y*32+x)*4;
                let dx=x as i32-16;let dy=y as i32-16;
                if dx*dx+dy*dy<205{
                    let color=if dx.abs()+dy.abs()<13{[80,231,184,255]}else{[24,55,78,255]};
                    pixels[p..p+4].copy_from_slice(&color);
                }
            }}
            let tray=Icon::from_rgba(pixels,32,32).ok().and_then(|icon|{
                TrayIconBuilder::new().with_menu(Box::new(menu)).with_tooltip("STALZONE Companion").with_icon(icon).build().ok()
            });
            let menu_ctx=ctx.clone();
            std::thread::spawn(move||while let Ok(event)=MenuEvent::receiver().recv(){
                let action=if event.id==ids.0{Some(Event::Show)}else if event.id==ids.1{Some(Event::ToggleMic)}else if event.id==ids.2{Some(Event::Exit)}else{None};
                if let Some(action)=action{
                    if matches!(action,Event::Show){
                        menu_ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                        menu_ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    }
                    let _=tx.send(action);menu_ctx.request_repaint();
                }
            });
            let manager=GlobalHotKeyManager::new().ok();
            let error=if tray.is_none(){Some("Системный трей недоступен.".into())}else if manager.is_none(){Some("Глобальные клавиши недоступны.".into())}else{None};
            Self{manager,hotkey:None,_tray:tray,error,rx}
        }
        pub fn register(&mut self,shortcut:&str)->Result<(),String>{
            let next:HotKey=shortcut.parse().map_err(|_|"Некорректный бинд. Пример: Ctrl+Q или F8.".to_owned())?;
            if self.hotkey.as_ref()==Some(&next){return Ok(());}
            let manager=self.manager.as_ref().ok_or("Глобальные клавиши недоступны.")?;
            manager.register(next).map_err(|e|format!("Бинд не зарегистрирован: {e}"))?;
            if let Some(previous)=self.hotkey.replace(next){let _=manager.unregister(previous);}
            Ok(())
        }
        pub fn poll(&self)->Option<Event>{self.rx.try_recv().ok()}
        pub fn can_hide(&self)->bool{self._tray.is_some()}
    }
}
#[cfg(not(windows))]
mod platform{
    use super::*;
    pub struct Desktop{pub error:Option<String>}
    impl Desktop{
        pub fn new(_: &egui::Context)->Self{Self{error:Some("Трей и глобальные клавиши доступны на Windows.".into())}}
        pub fn register(&mut self,_:&str)->Result<(),String>{Err("Только Windows".into())}
        pub fn poll(&self)->Option<Event>{None}
        pub fn can_hide(&self)->bool{false}
    }
}
pub use platform::Desktop;
