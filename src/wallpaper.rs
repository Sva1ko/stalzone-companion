use eframe::egui;
use image::{AnimationDecoder, ImageFormat};
use std::{io::{BufReader,Cursor},path::Path,time::{Duration,Instant}};
pub struct Wallpaper{
    frames:Vec<(egui::ColorImage,Duration)>,
    texture:Option<egui::TextureHandle>,
    current:usize,next:Instant,path:Option<String>,
    pub error:Option<String>,
}
impl Default for Wallpaper{
    fn default()->Self{Self{frames:Vec::new(),texture:None,current:0,next:Instant::now(),path:None,error:None}}
}
impl Wallpaper{
    pub fn unload(&mut self){self.frames.clear();self.texture=None;self.path=None;self.current=0;}
    fn load(&mut self,path:&str,ctx:&egui::Context)->Result<(),String>{
        self.unload();self.path=Some(path.into());
        let meta=std::fs::metadata(path).map_err(|e|e.to_string())?;
        if meta.len()>32*1024*1024{return Err("Фон должен занимать не более 32 МБ.".into());}
        let bytes=std::fs::read(path).map_err(|e|e.to_string())?;
        let format=image::guess_format(&bytes).map_err(|e|e.to_string())?;
        if format==ImageFormat::Gif{
            let decoder=image::codecs::gif::GifDecoder::new(BufReader::new(Cursor::new(bytes))).map_err(|e|e.to_string())?;
            // Bound decoded memory: 60 frames at 640x360 maximum.
            for frame in decoder.into_frames().take(60){
                let frame=frame.map_err(|e|e.to_string())?;
                let (n,d)=frame.delay().numer_denom_ms();
                let delay=Duration::from_millis(((n as f64/d.max(1) as f64).round() as u64).clamp(66,5000));
                let img=image::DynamicImage::ImageRgba8(frame.into_buffer()).thumbnail(640,360).to_rgba8();
                self.frames.push((egui::ColorImage::from_rgba_unmultiplied([img.width() as usize,img.height() as usize],img.as_raw()),delay));
            }
        }else if matches!(format,ImageFormat::Png|ImageFormat::Jpeg){
            let img=image::load_from_memory(&bytes).map_err(|e|e.to_string())?.thumbnail(1600,900).to_rgba8();
            self.frames.push((egui::ColorImage::from_rgba_unmultiplied([img.width() as usize,img.height() as usize],img.as_raw()),Duration::from_secs(60)));
        }else{return Err("Поддерживаются PNG, JPG и GIF.".into());}
        let first=self.frames.first().ok_or("В файле нет изображения")?;
        self.texture=Some(ctx.load_texture("local-wallpaper",first.0.clone(),egui::TextureOptions::LINEAR));
        self.next=Instant::now()+first.1;self.current=0;Ok(())
    }
    pub fn paint(&mut self,ui:&egui::Ui,custom:&str,animate:bool){
        if !custom.is_empty()&&self.path.as_deref()!=Some(custom){
            self.error=self.load(custom,ui.ctx()).err();
        }else if custom.is_empty()&&self.path.is_some(){self.unload();self.error=None;}
        let rect=ui.max_rect();
        let p=ui.painter();
        if let Some(texture)=self.texture.as_mut(){
            if animate&&self.frames.len()>1{
                if Instant::now()>=self.next{
                    self.current=(self.current+1)%self.frames.len();
                    texture.set(self.frames[self.current].0.clone(),egui::TextureOptions::LINEAR);
                    self.next=Instant::now()+self.frames[self.current].1;
                }
                ui.ctx().request_repaint_after(self.next.saturating_duration_since(Instant::now()));
            }
            p.image(texture.id(),rect,egui::Rect::from_min_max(egui::pos2(0.,0.),egui::pos2(1.,1.)),egui::Color32::WHITE);
            p.rect_filled(rect,egui::Rounding::ZERO,egui::Color32::from_black_alpha(170));
        }else{
            // The default background is deliberately static and clean. Only imported GIFs animate.
            p.rect_filled(rect,egui::Rounding::ZERO,crate::theme::BACKGROUND);
        }
    }
}
pub fn import(path:&Path,dir:&Path)->Result<String,String>{
    let ext=path.extension().and_then(|x|x.to_str()).unwrap_or("").to_ascii_lowercase();
    if !matches!(ext.as_str(),"png"|"jpg"|"jpeg"|"gif"){return Err("Выбери PNG, JPG или GIF.".into());}
    if std::fs::metadata(path).map_err(|e|e.to_string())?.len()>32*1024*1024{return Err("Файл больше 32 МБ.".into());}
    std::fs::create_dir_all(dir).map_err(|e|e.to_string())?;
    let target=dir.join(format!("wallpaper.{ext}"));
    if path!=target{std::fs::copy(path,&target).map_err(|e|e.to_string())?;}
    Ok(target.to_string_lossy().into_owned())
}
