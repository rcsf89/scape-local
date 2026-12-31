//! Original native GDI artwork for the three locally selectable appearance themes.
//!
//! Theme mapping (persisted `AppearanceTheme` variants are unchanged, so saved
//! preferences keep working; only the artwork behind each variant changed):
//! `PulseControl` = A · Noir Instrumento, `AuroraGlass` = B · Aurora Viva,
//! `SpectrumStudio` = C · Órbita.
//! The painter accepts the local draft, synthetic preview samples and a bounded,
//! read-only telemetry snapshot supplied by the existing confirmed session.
//! It owns no HWND, HID, audio endpoint, timer, file, network or global setting.
use crate::{
    app::{AppearanceTheme, Profile, UiLanguage},
    eq::EqPreset,
    rgb::Rgb,
    localization::{tr,fmt as loc_fmt,eq_preset_label,local_profile_label,appearance_theme_label},
};
use windows_sys::Win32::{
    Foundation::{COLORREF, POINT, RECT},
    Graphics::Gdi::*,
};

/// Windows COLORREF uses 0x00BBGGRR, unlike the hex colours in a design spec.
pub const fn colour(rgb: u32) -> COLORREF {
    ((rgb & 0xFF0000) >> 16) | (rgb & 0x00FF00) | ((rgb & 0x0000FF) << 16)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub background: COLORREF,
    pub panel: COLORREF,
    pub sidebar: COLORREF,
    pub text: COLORREF,
    pub muted: COLORREF,
    pub accent: COLORREF,
    pub secondary: COLORREF,
    pub tertiary: COLORREF,
    pub stroke: COLORREF,
    pub button: COLORREF,
    pub hover: COLORREF,
    pub radius: i32,
    pub is_dark: bool,
}
pub fn palette(theme: AppearanceTheme) -> Palette {
    match theme {
        // B · Aurora Viva: deep blue glass, mint/violet/pink signal colours.
        AppearanceTheme::AuroraGlass => Palette {
            background:colour(0x0E1420), panel:colour(0x1A2436), sidebar:colour(0x121B2B),
            text:colour(0xF2F7FF), muted:colour(0xB9C6DE), accent:colour(0x6EE7D8),
            secondary:colour(0x8B7CFF), tertiary:colour(0xFF7AC6), stroke:colour(0x3A4A66),
            button:colour(0x24314A), hover:colour(0x2E3E5E), radius:20,is_dark:true,
        },
        // C · Órbita: porcelain ground, petrol ink, coral signal.
        AppearanceTheme::SpectrumStudio => Palette {
            background:colour(0xF7F3EC),panel:colour(0xFFFFFF),sidebar:colour(0xEFE7DA),
            text:colour(0x14323B),muted:colour(0x42565F),accent:colour(0x0E6B7A),
            secondary:colour(0xFF7A59),tertiary:colour(0xF2B544),stroke:colour(0xC9BBA6),
            button:colour(0xE9E0D2),hover:colour(0xDCCFB8),radius:18,is_dark:false,
        },
        // A · Noir Instrumento: Fractal black, white, one coral signal.
        AppearanceTheme::PulseControl => Palette {
            background:colour(0x0A0A0B),panel:colour(0x141416),sidebar:colour(0x0F0F11),
            text:colour(0xFFFFFF),muted:colour(0xB8B8BE),accent:colour(0xFFFFFF),
            secondary:colour(0xFF5C39),tertiary:colour(0xFF5C39),stroke:colour(0x2E2E33),
            button:colour(0x1C1C1F),hover:colour(0x26262B),radius:10,is_dark:true,
        },
    }
}
/// When Windows requests high contrast, use the user's actual system colours
/// rather than assuming high contrast means a black background.
pub fn effective_palette(theme: AppearanceTheme, high_contrast: bool) -> Palette {
    let p=palette(theme);
    if !high_contrast { return p; }
    unsafe {
        let surface=GetSysColor(COLOR_WINDOW);
        let text=GetSysColor(COLOR_WINDOWTEXT);
        let accent=GetSysColor(COLOR_HIGHLIGHT);
        Palette {
            background:surface,panel:surface,sidebar:surface,text,muted:text,accent,
            secondary:text,tertiary:text,stroke:text,button:GetSysColor(COLOR_BTNFACE),
            hover:accent,radius:p.radius,is_dark:luminance(surface)<0.3,
        }
    }
}

fn channel(c:COLORREF,i:u32)->u8 { ((c>>(i*8))&0xff) as u8 }
fn rgb_value(r:u8,g:u8,b:u8)->COLORREF { u32::from(r)|(u32::from(g)<<8)|(u32::from(b)<<16) }
pub fn blend(a:COLORREF,b:COLORREF,amount:f32)->COLORREF {
    let t=if amount.is_finite(){amount.clamp(0.0,1.0)}else{0.0};
    let mix=|i|((f32::from(channel(a,i))*(1.0-t)+f32::from(channel(b,i))*t).round()) as u8;
    rgb_value(mix(0),mix(1),mix(2))
}
fn luminance(c:COLORREF)->f64 {
    let linear=|i| {
        let x=f64::from(channel(c,i))/255.0;
        if x<=0.04045 {x/12.92}else{((x+0.055)/1.055).powf(2.4)}
    };
    0.2126*linear(0)+0.7152*linear(1)+0.0722*linear(2)
}
pub fn contrast_ratio(a:COLORREF,b:COLORREF)->f64 {
    let (a,b)=(luminance(a),luminance(b));
    (a.max(b)+0.05)/(a.min(b)+0.05)
}

/// Accent fills and LED colours are decorative; use contrasting ink for
/// their essential labels. No information is conveyed by a hue alone.
pub fn ink_on(surface:COLORREF)->COLORREF {
    let white=colour(0xFFFFFF);
    let black=colour(0x111111);
    if contrast_ratio(surface,white)>=contrast_ratio(surface,black){white}else{black}
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub phase:f64,
    pub glow:f32,
    pub sweep:f32,
    pub float:f32,
}
pub fn motion(now_seconds:f64,reduced:bool)->Motion {
    if reduced || !now_seconds.is_finite() {
        return Motion{phase:0.0,glow:0.25,sweep:0.5,float:0.0};
    }
    let phase=now_seconds.rem_euclid(8.0)/8.0;
    let wave=(std::f64::consts::TAU*phase).sin() as f32;
    Motion{phase,glow:0.45+0.25*wave,sweep:0.5+0.5*wave,float:wave}
}

/// Hand-rolled cubic-bézier easing (Bézier Easing / Motion principles):
/// solves x(t) by Newton iteration with a bisection fallback, then returns
/// y(t). Inputs are clamped; non-finite input yields the settled value 1.
pub fn cubic_bezier(x1:f64,y1:f64,x2:f64,y2:f64,x:f64)->f64{
    if !x.is_finite(){return 1.0}
    let x=x.clamp(0.0,1.0);
    if x==0.0||x==1.0{return x}
    let (x1,x2)=(x1.clamp(0.0,1.0),x2.clamp(0.0,1.0));
    let sample=|a:f64,b:f64,t:f64|{
        let u=1.0-t;
        3.0*u*u*t*a+3.0*u*t*t*b+t*t*t
    };
    let slope=|a:f64,b:f64,t:f64|{
        let u=1.0-t;
        3.0*u*u*a+6.0*u*t*(b-a)+3.0*t*t*(1.0-b)
    };
    let mut t=x;
    for _ in 0..8 {
        let err=sample(x1,x2,t)-x;
        if err.abs()<1e-6{break}
        let d=slope(x1,x2,t);
        if d.abs()<1e-6{break}
        t=(t-err/d).clamp(0.0,1.0);
    }
    if (sample(x1,x2,t)-x).abs()>=1e-4 {
        let (mut lo,mut hi)=(0.0f64,1.0f64);
        for _ in 0..32 {
            t=(lo+hi)/2.0;
            if sample(x1,x2,t)<x{lo=t}else{hi=t}
        }
    }
    sample(y1,y2,t)
}
/// Ease-out with a small overshoot (Animate UI pop / toggle bounce feel).
pub fn ease_out_back(x:f64)->f64{
    if !x.is_finite(){return 1.0}
    let x=x.clamp(0.0,1.0);
    if x==0.0||x==1.0{return x}
    let c=1.70158f64;
    let u=x-1.0;
    1.0+(c+1.0)*u*u*u+c*u*u
}
/// Analytic critically/under-damped spring progress from 0 to 1 over
/// `elapsed` seconds (Motion springs). `stiffness`/`damping` follow the
/// usual mass=1 convention; the result may overshoot slightly and always
/// settles at exactly 1 once the envelope is negligible.
pub fn spring_progress(elapsed:f64,stiffness:f64,damping:f64)->f64{
    if !elapsed.is_finite()||elapsed<=0.0{return 0.0}
    let k=stiffness.max(1.0);
    let omega=k.sqrt();
    let zeta=(damping/(2.0*omega)).clamp(0.05,2.0);
    if zeta>=1.0 {
        // Critically/over-damped: monotone approach, no overshoot.
        let t=elapsed*omega*(1.0+(zeta-1.0)*0.5);
        return (1.0-(1.0+t)*(-t).exp()).clamp(0.0,1.0);
    }
    let wd=omega*(1.0-zeta*zeta).sqrt();
    let envelope=(-zeta*omega*elapsed).exp();
    if envelope<0.001{return 1.0}
    1.0-envelope*((wd*elapsed).cos()+(zeta*omega/wd)*(wd*elapsed).sin())
}
/// Per-theme entrance progress for dashboard cards. A is dry and short
/// (120–200 ms), B elastic, C gravitational. Reduced motion settles at 1.
pub fn entry_progress(theme:AppearanceTheme,now_seconds:f64,reduced:bool,stagger:usize)->f64{
    if reduced||!now_seconds.is_finite(){return 1.0}
    let delay=stagger as f64*0.045;
    let t=(now_seconds-delay).max(0.0);
    match theme {
        AppearanceTheme::PulseControl=>cubic_bezier(0.22,1.0,0.36,1.0,t/0.18),
        AppearanceTheme::AuroraGlass=>ease_out_back(t/0.55),
        AppearanceTheme::SpectrumStudio=>spring_progress(t,90.0,13.0),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BoxRect {
    pub left:i32,pub top:i32,pub right:i32,pub bottom:i32,
}
impl BoxRect {
    fn from_rect(r:RECT)->Self{
        Self{left:r.left,top:r.top,right:r.right.max(r.left),bottom:r.bottom.max(r.top)}
    }
    fn rect(self)->RECT{RECT{left:self.left,top:self.top,right:self.right,bottom:self.bottom}}
    fn w(self)->i32{self.right.saturating_sub(self.left).max(0)}
    fn h(self)->i32{self.bottom.saturating_sub(self.top).max(0)}
    fn usable(self)->bool{self.w()>1&&self.h()>1}
    fn empty(self)->Self{Self{left:self.left,right:self.left,top:self.top,bottom:self.top}}
    fn inset(self,n:i32)->Self{
        let d=n.max(0).min(self.w()/2).min(self.h()/2);
        Self{left:self.left+d,top:self.top+d,right:self.right-d,bottom:self.bottom-d}
    }
    fn slice_x(self,a:i32,b:i32)->Self {
        let a=a.clamp(0,self.w()); let b=b.clamp(a,self.w());
        Self{left:self.left+a,right:self.left+b,..self}
    }
    fn slice_y(self,a:i32,b:i32)->Self {
        let a=a.clamp(0,self.h()); let b=b.clamp(a,self.h());
        Self{top:self.top+a,bottom:self.top+b,..self}
    }
    fn xy(self,x:i32,y:i32)->POINT{
        POINT{x:self.left+x.clamp(0,self.w()),y:self.top+y.clamp(0,self.h())}
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct DashboardLayout {
    pub header:BoxRect,
    pub headset:BoxRect,
    pub equalizer:BoxRect,
    pub rgb:BoxRect,
    pub status:BoxRect,
}

/// The dashboard and the connection indicator use the same local freshness
/// policy. Aging is presentation-only; it must never trigger device traffic.
pub const DASHBOARD_STATUS_FRESH_SECONDS:u64=30;

/// Read-only snapshot for presentation, never a hardware permit. An old
/// reading may be displayed as historical, but may not claim a current state.
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct DashboardTelemetry {
    battery_percent:Option<u8>,
    connected:Option<bool>,
    charging:Option<bool>,
    age_seconds:Option<u64>,
}
impl DashboardTelemetry {
    /// Supply the last observation from the existing explicit live job, not a
    /// desired draft, a USB inventory flag or a synthetic battery alert.
    pub fn from_live_read(open:bool,busy:bool,status:&crate::mic::HeadsetStatus,age:Option<u64>)->Self {
        if !open || busy || age.is_none() {return Self::default()}
        let headset=status.connected==Some(true);
        Self{
            battery_percent:if headset{status.battery_percent.filter(|n|*n<=100)}else{None},
            connected:status.connected,
            charging:if headset{status.charging}else{None},
            age_seconds:age,
        }
    }
    fn fresh(&self)->bool { self.age_seconds.is_some_and(|s|s<=DASHBOARD_STATUS_FRESH_SECONDS) }
    fn battery_text(&self,lang:UiLanguage)->String {
        let Some(n)=self.battery_percent else{return tr(lang,"Bateria desconhecida").to_owned()};
        let key=if self.fresh(){"{0}% · bateria"}else{"{0}% · última leitura"};
        loc_fmt(lang,key,&[&n.to_string()])
    }
    fn connection_text(&self,lang:UiLanguage)->String {
        let Some(age)=self.age_seconds else{return tr(lang,"Ligação desconhecida").to_owned()};
        if !self.fresh(){return loc_fmt(lang,"Leitura antiga ({0}s)",&[&age.to_string()])}
        let key=match self.connected{
            Some(true)=>"Ligado (lido há {0}s)",
            Some(false)=>"Sem ligação (lido há {0}s)",
            None=>return tr(lang,"Ligação desconhecida").to_owned(),
        };
        loc_fmt(lang,key,&[&age.to_string()])
    }
    fn charging_text(&self,lang:UiLanguage)->String {
        let value=if self.fresh(){
            match self.charging{Some(true)=>"Sim",Some(false)=>"Não",None=>"Desconhecido"}
        }else{"Desconhecido"};
        loc_fmt(lang,"Carregamento: {0}",&[tr(lang,value)])
    }
}

/// Snapshot of the local library and separately observed device telemetry.
/// A selected library profile is not a claim about a headset slot.
#[derive(Clone,Debug,Default,PartialEq,Eq)]
pub struct DashboardSummary {
    /// Stable, untranslated profile names used for identity.
    pub profiles: Vec<String>,
    /// Presentation labels in the same index order. Never used for identity.
    pub display_profiles: Vec<String>,
    pub selected_index: usize,
    pub rules_count: usize,
    pub pinned: bool,
    pub telemetry: DashboardTelemetry,
}
impl DashboardSummary {
    fn active(&self)->Option<&str>{
        self.profiles.get(self.selected_index).map(String::as_str)
    }
    fn display_at(&self,i:usize)->Option<&str>{
        let raw=self.profiles.get(i)?.as_str();
        if self.display_profiles.len()!=self.profiles.len(){return Some(raw)}
        Some(self.display_profiles.get(i).map(String::as_str).filter(|s|!s.is_empty()).unwrap_or(raw))
    }
    fn active_display(&self)->Option<&str>{self.display_at(self.selected_index)}
    fn others(&self)->String{
        let mut names=self.profiles.iter().enumerate()
            .filter(|(i,_)|*i!=self.selected_index)
            .take(2).filter_map(|(i,_)|self.display_at(i)).collect::<Vec<_>>().join(" · ");
        let count=self.profiles.len().saturating_sub(if self.active().is_some(){1}else{0});
        if count>2{names.push_str(&format!(" · +{}",count-2));}
        names
    }
}

/// Four-panel bento. Órbita reverses both rows, while Noir uses a compact
/// equipment card/increased EQ and a wide RGB card/compact profile card.
/// Tiny surfaces fall back safely without producing negative rectangles.
pub fn dashboard_layout(rect:RECT,theme:AppearanceTheme)->DashboardLayout {
    let original=BoxRect::from_rect(rect);
    if original.w()>32768 || original.h()>32768 {
        let e=original.empty();
        return DashboardLayout{header:e,headset:e,equalizer:e,rgb:e,status:e};
    }
    let pad=if original.w()<240||original.h()<120{5}else{12};
    let r=original.inset(pad);
    let header_h=if r.h()>=160{29}else{(r.h()/4).min(23)};
    let header=r.slice_y(0,header_h);
    let body=r.slice_y((header_h+6).min(r.h()),r.h());
    let empty=body.empty();
    if body.w()<240||body.h()<88 {
        return DashboardLayout{header,headset:body,equalizer:empty,rgb:empty,status:empty};
    }
    let gap=8;
    let top_height=(body.h()-gap)/2;
    let top=body.slice_y(0,top_height);
    let bottom=body.slice_y(top_height+gap,body.h());
    let (a,b)=match theme {
        AppearanceTheme::AuroraGlass=>(45,45),
        AppearanceTheme::SpectrumStudio=>(55,55),
        AppearanceTheme::PulseControl=>(38,62),
    };
    let x1=(body.w()-gap)*a/100;
    let x2=(body.w()-gap)*b/100;
    let tl=top.slice_x(0,x1);let tr=top.slice_x(x1+gap,body.w());
    let bl=bottom.slice_x(0,x2);let br=bottom.slice_x(x2+gap,body.w());
    if theme==AppearanceTheme::SpectrumStudio {
        DashboardLayout{header,headset:tr,equalizer:tl,rgb:br,status:bl}
    }else{
        DashboardLayout{header,headset:tl,equalizer:tr,rgb:bl,status:br}
    }
}

/// A local preview sampled on a logarithmic 20 Hz–20 kHz axis. The result
/// depends only on the draft's real filters; no temporal animation changes it.
pub fn eq_samples(preset:&EqPreset,count:usize)->Result<Vec<f32>,String>{
    let n=count.clamp(2,512);
    (0..n).map(|i|{
        let f=(20.0f64*1000.0f64.powf(i as f64/(n-1) as f64)).clamp(20.0,20_000.0);
        preset.response_db(f as f32)
    }).collect()
}

fn curve_limit(values:&[f32])->Option<f64>{
    if values.len()<2||values.len()>4096||values.iter().any(|v|!v.is_finite()){return None}
    let peak=values.iter().map(|v|f64::from(*v).abs()).fold(12.0f64,f64::max);
    Some((peak/6.0).ceil()*6.0)
}
fn curve_points(r:BoxRect,values:&[f32],limit:f64)->Vec<POINT>{
    if !r.usable()||!limit.is_finite()||limit<=0.0{return Vec::new()}
    let n=values.len().saturating_sub(1).max(1) as f64;
    let xmax=(r.w()-1).max(0) as f64; let ymax=(r.h()-1).max(0) as f64;
    values.iter().enumerate().map(|(i,v)|{
        let x=(xmax*i as f64/n).round() as i32;
        let y=(ymax*(0.5-f64::from(*v)/(2.0*limit))).round() as i32;
        r.xy(x,y)
    }).collect()
}
fn freq_pos(r:BoxRect,hz:f32)->i32{
    let t=((f64::from(hz).clamp(20.0,20_000.0)/20.0).ln()/1000.0f64.ln()).clamp(0.0,1.0);
    r.left+((r.w()-1).max(0) as f64*t).round() as i32
}
fn gain_pos(r:BoxRect,db:f32,limit:f64)->i32{
    let t=(0.5-f64::from(db)/(2.0*limit)).clamp(0.0,1.0);
    r.top+((r.h()-1).max(0) as f64*t).round() as i32
}

#[derive(Clone)]
struct HeadsetGeometry{
    headband:Vec<POINT>,
    cups:[BoxRect;2],
    leds:[POINT;12],
    centre:POINT,
    led_r:i32,
}
fn headset_geometry(r:BoxRect)->Option<HeadsetGeometry>{
    if r.w()<72||r.h()<56||r.w()>32768||r.h()>32768{return None}
    let w=r.w() as f64; let h=r.h() as f64;
    let cx=w*0.5;let cy=h*0.55;let rx=(w*0.32).min(h*0.65);
    let ry=(h*0.43).min(w*0.30);
    let point=|x:f64,y:f64|r.xy(x.round() as i32,y.round() as i32);
    let headband=(0..=32).map(|i|{
        let a=std::f64::consts::PI*(1.0+i as f64/32.0);
        point(cx+rx*a.cos(),cy+ry*a.sin())
    }).collect();
    let cw=(rx*0.56).clamp(14.0,56.0);
    let ch=(h*0.39).clamp(22.0,72.0);
    let cup=|x:f64|{
        let a=point(x-cw/2.0,cy-h*0.07);
        let b=point(x+cw/2.0,cy-h*0.07+ch);
        BoxRect{left:a.x,top:a.y,right:b.x,bottom:b.y}
    };
    let cups=[cup(cx-rx),cup(cx+rx)];
    let led_r=((cw.min(ch)*0.085).round() as i32).clamp(2,5);
    let leds=std::array::from_fn(|i|{
        let c=cups[i/6];
        let angle=std::f64::consts::TAU*(i%6) as f64/6.0-std::f64::consts::FRAC_PI_2;
        POINT{x:(c.left+c.w()/2)+((c.w() as f64*0.31)*angle.cos()).round() as i32,
              y:(c.top+c.h()/2)+((c.h() as f64*0.32)*angle.sin()).round() as i32}
    });
    Some(HeadsetGeometry{headband,cups,leds,centre:point(cx,h*0.50),led_r})
}

// The wrappers own GDI resources only while drawing. Selected objects are
// always restored before deletion, even on early return/unwind. Stock objects
// are selected but never deleted. No long-lived brushes or fonts are cached.
struct GdiObject(HGDIOBJ);
impl GdiObject {
    fn new(h:HGDIOBJ)->Option<Self>{if h.is_null(){None}else{Some(Self(h))}}
}
impl Drop for GdiObject{fn drop(&mut self){unsafe{DeleteObject(self.0);}}}
struct Selection{dc:HDC,old:HGDIOBJ}
impl Selection {
    fn new(dc:HDC,obj:HGDIOBJ)->Option<Self>{
        if dc.is_null()||obj.is_null(){return None}
        let old=unsafe{SelectObject(dc,obj)};
        if old.is_null()||old as isize == -1 {None}else{Some(Self{dc,old})}
    }
}
impl Drop for Selection{fn drop(&mut self){unsafe{SelectObject(self.dc,self.old);}}}
struct SavedDc{dc:HDC,level:i32}
impl SavedDc{fn new(dc:HDC)->Option<Self>{let level=unsafe{SaveDC(dc)};if level==0{None}else{Some(Self{dc,level})}}}
impl Drop for SavedDc{fn drop(&mut self){unsafe{RestoreDC(self.dc,self.level);}}}
struct MemoryDc(HDC);
impl Drop for MemoryDc{fn drop(&mut self){unsafe{DeleteDC(self.0);}}}

fn fill(dc:HDC,r:BoxRect,c:COLORREF){
    if !r.usable(){return}
    let Some(brush)=GdiObject::new(unsafe{CreateSolidBrush(c)})else{return};
    unsafe{FillRect(dc,&r.rect(),brush.0);}
}
fn shape(dc:HDC,r:BoxRect,fill_colour:COLORREF,border:COLORREF,radius:i32,width:i32,ellipse:bool){
    if !r.usable(){return}
    let Some(brush)=GdiObject::new(unsafe{CreateSolidBrush(fill_colour)})else{return};
    let Some(pen)=GdiObject::new(unsafe{CreatePen(PS_SOLID,width.max(1),border)})else{return};
    let Some(_brush)=Selection::new(dc,brush.0)else{return};
    let Some(_pen)=Selection::new(dc,pen.0)else{return};
    let rr=radius.max(0).min(r.w()/2).min(r.h()/2)*2;
    unsafe{
        if ellipse{Ellipse(dc,r.left,r.top,r.right,r.bottom);}
        else if rr>0{RoundRect(dc,r.left,r.top,r.right,r.bottom,rr,rr);}
        else{Rectangle(dc,r.left,r.top,r.right,r.bottom);}
    }
}
fn line(dc:HDC,points:&[POINT],c:COLORREF,width:i32){
    if points.len()<2||points.len()>4096{return}
    let Some(pen)=GdiObject::new(unsafe{CreatePen(PS_SOLID,width.max(1),c)})else{return};
    let Some(_pen)=Selection::new(dc,pen.0)else{return};
    unsafe{Polyline(dc,points.as_ptr(),points.len() as i32);}
}
fn stroke(dc:HDC,x1:i32,y1:i32,x2:i32,y2:i32,c:COLORREF,width:i32){
    line(dc,&[POINT{x:x1,y:y1},POINT{x:x2,y:y2}],c,width)
}
fn text(dc:HDC,r:BoxRect,s:&str,size:i32,weight:i32,c:COLORREF){
    if !r.usable()||s.is_empty(){return}
    // Bounds are small; cap untrusted draft text and let DrawText show an ellipsis.
    let chars:Vec<u16>=s.encode_utf16().take(256).collect();
    let face:Vec<u16>="Segoe UI".encode_utf16().chain(Some(0)).collect();
    let Some(_state)=SavedDc::new(dc)else{return};
    let font=GdiObject::new(unsafe{CreateFontW(-size.clamp(9,28),0,0,0,weight,0,0,0,
       u32::from(DEFAULT_CHARSET),u32::from(OUT_DEFAULT_PRECIS),u32::from(CLIP_DEFAULT_PRECIS),
       u32::from(CLEARTYPE_QUALITY),u32::from(DEFAULT_PITCH|FF_DONTCARE),face.as_ptr())});
    let _font=font.as_ref().and_then(|f|Selection::new(dc,f.0));
    let mut rect=r.rect();
    unsafe{
        SetBkMode(dc,TRANSPARENT as i32);SetTextColor(dc,c);
        DrawTextW(dc,chars.as_ptr(),chars.len() as i32,&mut rect,
            DT_SINGLELINE|DT_END_ELLIPSIS|DT_NOPREFIX|DT_VCENTER|DT_LEFT);
    }
}
fn soft_background(dc:HDC,r:BoxRect,p:Palette,m:Motion,theme:AppearanceTheme,hc:bool){
    fill(dc,r,p.background);
    if hc {return}
    match theme {
        // A · Noir: flat black with one hairline of signal colour.
        AppearanceTheme::PulseControl=>{
            let y=r.top+2;
            stroke(dc,r.left,y,r.right,y,blend(p.background,p.secondary,0.55),1);
        }
        // B · Aurora Viva: gradient bands plus a drifting glass bubble
        // (simulated liquid glass: blended ellipses, no real blur/shader).
        AppearanceTheme::AuroraGlass=>{
            let highlight=blend(p.background,p.secondary,0.16+0.05*m.glow);
            for i in 0..12 {
                let part=r.slice_y(r.h()*i/12,r.h()*(i+1)/12);
                fill(dc,part,blend(highlight,p.background,i as f32/11.0));
            }
            let drift=(m.phase*std::f64::consts::TAU).sin() as f32;
            let cx=r.left+r.w()/2+(drift*r.w() as f32*0.28) as i32;
            let cy=r.top+r.h()/3;
            let rad=(r.w().min(r.h())/4).max(8);
            for i in (0..5).rev() {
                let rr=rad-i*rad/6;
                let boxr=BoxRect{left:cx-rr,top:cy-rr,right:cx+rr,bottom:cy+rr};
                let g=blend(p.background,p.accent,0.05+0.03*(5-i) as f32);
                shape(dc,boxr,g,g,rr,1,true);
            }
            // Specular rim on the upper-left edge of the bubble.
            let rim=BoxRect{left:cx-rad,top:cy-rad,right:cx+rad,bottom:cy+rad};
            shape(dc,rim,blend(p.background,p.accent,0.20),blend(p.background,p.text,0.35),rad,1,true);
            let inner=rim.inset((rad/5).max(2));
            let g=blend(p.background,p.secondary,0.14);
            shape(dc,inner,g,g,inner.w()/2,1,true);
        }
        // C · Órbita: faint concentric orbit rings breathing with phase.
        AppearanceTheme::SpectrumStudio=>{
            let cx=r.left+r.w()/2;let cy=r.top+r.h()/2;
            let base=(r.w().min(r.h())/2).max(8);
            let breathe=1.0+0.02*m.float;
            for i in 1..=4 {
                let rad=(base as f32*breathe*i as f32/4.0) as i32;
                let boxr=BoxRect{left:cx-rad,top:cy-rad,right:cx+rad,bottom:cy+rad};
                let g=blend(p.background,p.accent,0.05+0.02*i as f32);
                shape(dc,boxr,p.background,g,rad,1,true);
            }
        }
    }
}
fn card(dc:HDC,r:BoxRect,p:Palette,theme:AppearanceTheme,activity:Motion,hc:bool){
    if !r.usable(){return}
    let bg=p.panel;
    let stroke_colour=if hc{p.stroke}else{
        match theme {
            AppearanceTheme::AuroraGlass=>blend(p.stroke,p.accent,0.18*activity.glow),
            AppearanceTheme::SpectrumStudio=>blend(p.stroke,p.accent,0.25),
            AppearanceTheme::PulseControl=>p.stroke,
        }
    };
    shape(dc,r,bg,stroke_colour,p.radius,1,false);
    if hc||r.w()<=55||r.h()<=36{return}
    match theme {
        // A · Noir: one short coral tick, instrument marking.
        AppearanceTheme::PulseControl=>{
            let (x,y)=(r.left+12,r.top+9);
            stroke(dc,x,y,x+22,y,p.secondary,2);
        }
        // B · Aurora Viva: glass highlight band along the top edge.
        AppearanceTheme::AuroraGlass=>{
            let band=BoxRect{left:r.left+10,top:r.top+2,right:r.right-10,bottom:r.top+7};
            let g=blend(bg,p.text,0.10+0.05*activity.glow);
            shape(dc,band,g,g,3,1,false);
        }
        // C · Órbita: coral satellite dot on the card's orbit corner.
        AppearanceTheme::SpectrumStudio=>{
            dot(dc,POINT{x:r.right-14,y:r.top+13},4,p.secondary,p.panel);
            dot(dc,POINT{x:r.right-14,y:r.top+13},2,p.panel,p.panel);
        }
    }
}
fn dot(dc:HDC,centre:POINT,r:i32,c:COLORREF,b:COLORREF){
    let boxr=BoxRect{left:centre.x-r,top:centre.y-r,right:centre.x+r+1,bottom:centre.y+r+1};
    shape(dc,boxr,c,b,r,1,true);
}

fn draw_headset(dc:HDC,r:BoxRect,p:Palette,leds:Option<[Rgb;12]>,m:Motion,hc:bool) {
    let area=r.inset(5);
    let Some(geo)=headset_geometry(area)else{return};
    let Some(_clip)=SavedDc::new(dc)else{return};
    unsafe{IntersectClipRect(dc,area.left,area.top,area.right,area.bottom);}
    // Soft concentric rings suggest a lit object. In high contrast all
    // decoration is static and omitted; the schematic still has clear edges.
    if !hc {
        let radius=(area.w().min(area.h())/3).max(4);
        for i in (0..4).rev() {
            let rad=radius+i*7;
            let rr=BoxRect{left:geo.centre.x-rad,top:geo.centre.y-rad/2,
                right:geo.centre.x+rad,bottom:geo.centre.y+rad/2};
            let g=blend(p.panel,p.secondary,(4-i) as f32*0.018*(0.7+m.glow));
            shape(dc,rr,g,g,8,1,true);
        }
    }
    let frame=if hc{p.text}else{blend(p.stroke,p.text,0.22)};
    let band=(area.h()/13).clamp(4,13);
    line(dc,&geo.headband,frame,band);
    line(dc,&geo.headband,if hc{p.panel}else{blend(frame,p.accent,0.60)},(band/3).max(1));
    for (side,c) in geo.cups.iter().enumerate() {
        let outer=if hc{p.panel}else{blend(p.panel,p.sidebar,0.30)};
        shape(dc,*c,outer,if hc{p.text}else{p.accent},(c.w()/3).min(11),2,false);
        let inner=c.inset(6);
        if inner.usable() {
            shape(dc,inner,if hc{p.panel}else{blend(outer,p.background,0.55)},
                if hc{p.text}else{p.stroke},6,1,false);
        }
        // Six marks per ear cup, matching the documented twelve LED count.
        for i in 0..6 {
            let k=side*6+i;
            let pt=geo.leds[k];
            let c=leds.map(|a|rgb_value(a[k].r,a[k].g,a[k].b)).unwrap_or(p.stroke);
            if !hc {
                let glow=blend(p.panel,c,0.25+0.22*m.glow);
                dot(dc,pt,geo.led_r+2,glow,glow);
            }
            dot(dc,pt,geo.led_r,c,if hc{p.text}else{blend(c,p.text,0.30)});
        }
    }
}

fn draw_headset_card(dc:HDC,r:BoxRect,p:Palette,theme:AppearanceTheme,leds:Option<[Rgb;12]>,m:Motion,hc:bool,lang:UiLanguage){
    if !r.usable(){return}
    card(dc,r,p,theme,m,hc);
    let body=r.inset(10);
    text(dc,body.slice_y(0,24),tr(lang,"Iluminação"),15,FW_SEMIBOLD as i32,p.text);
    if body.h()>68 {
        draw_headset(dc,body.slice_y(25,body.h()-21),p,leds,m,hc);
        text(dc,body.slice_y(body.h()-20,body.h()),tr(lang,"12 LEDs · sem comunicação"),12,FW_NORMAL as i32,p.muted);
    }else{
        text(dc,body.slice_y(24,body.h()),tr(lang,"Pré-visualização local"),12,FW_NORMAL as i32,p.muted);
    }
}

fn draw_eq_card(dc:HDC,r:BoxRect,p:Palette,theme:AppearanceTheme,values:&[f32],
                preset:Option<&EqPreset>,m:Motion,hc:bool,lang:UiLanguage){
    if !r.usable(){return}
    card(dc,r,p,theme,m,hc);
    let b=r.inset(10);
    let caption=preset.map_or_else(||tr(lang,"Equalização").to_owned(),|p|format!("{} · {}",tr(lang,"Equalização"),eq_preset_label(lang,p)));
    text(dc,b.slice_y(0,23),&caption,15,FW_SEMIBOLD as i32,p.text);
    let Some(limit)=curve_limit(values)else {
        text(dc,b.slice_y(24,b.h()),tr(lang,"Sem dados de EQ"),12,FW_NORMAL as i32,p.muted);return
    };
    if b.h()<62||b.w()<90{
        text(dc,b.slice_y(24,b.h()),tr(lang,"Resposta em frequência"),12,FW_NORMAL as i32,p.muted);return
    }
    let y_end=b.h()-17;
    let axis=b.slice_y(27,y_end);
    let plot=axis.slice_x(28,axis.w()-3);
    if !plot.usable(){return}
    let grid=if hc{p.text}else{blend(p.panel,p.stroke,0.68)};
    let zero=if hc{p.text}else{blend(p.stroke,p.text,0.35)};
    // Log-frequency grid; labels are technical units, not invented response.
    for hz in [20.0f32,100.0,1000.0,10000.0,20000.0] {
        let x=freq_pos(plot,hz);
        stroke(dc,x,plot.top,x,plot.bottom-1,grid,1);
    }
    for i in 0..=4 {
        let y=plot.top+(plot.h()-1)*i/4;
        stroke(dc,plot.left,y,plot.right-1,y,if i==2{zero}else{grid},1);
    }
    let lab=|y:i32,label:String|{
        text(dc,BoxRect{left:b.left,top:(y-8).max(b.top),right:plot.left-2,bottom:(y+8).min(b.bottom)},
            &label,10,FW_NORMAL as i32,p.muted)
    };
    lab(plot.top,format!("+{limit:.0}"));
    lab(plot.top+plot.h()/2,"0".into());
    lab(plot.bottom-1,format!("-{limit:.0}"));
    // In a narrow card, show three endpoints/centre to avoid overlapping text.
    for (hz,caption) in [(20.0,"20"),(1000.0,"1k"),(20000.0,"20k")] {
        let x=freq_pos(plot,hz);
        let width=(plot.w()/4).max(20).min(35);
        let left=(x-width/2).clamp(plot.left,(plot.right-width).max(plot.left));
        text(dc,BoxRect{left,top:axis.bottom+1,right:(left+width).min(plot.right),bottom:b.bottom},
            caption,10,FW_NORMAL as i32,p.muted);
    }
    let points=curve_points(plot,values,limit);
    let Some(_clip)=SavedDc::new(dc)else{return};
    unsafe{IntersectClipRect(dc,plot.left,plot.top,plot.right,plot.bottom);}
    let trace=if hc{p.text}else{p.accent};
    if !hc{line(dc,&points,blend(p.panel,trace,0.23+0.12*m.glow),6);}
    line(dc,&points,trace,2);
    if let Some(pr)=preset{
        // Mark only actual configured bands, at their real combined response.
        for (i,band) in pr.bands.iter().take(5).enumerate() {
            if let Ok(db)=pr.response_db(band.freq_hz as f32){
                let marker=POINT{x:freq_pos(plot,band.freq_hz as f32),y:gain_pos(plot,db,limit)};
                let c=if hc{p.text}else{[p.secondary,p.tertiary,p.accent][i%3]};
                dot(dc,marker,3,c,if hc{p.panel}else{p.text});
            }
        }
    }
}
fn theme_name(t:AppearanceTheme,lang:UiLanguage)->&'static str{
    appearance_theme_label(lang,t)
}
/// Draw a bounded battery icon from a known percentage only. Unknown does
/// not draw an empty battery (which could be mistaken for a verified zero).
fn draw_battery_icon(dc:HDC,r:BoxRect,percent:u8,fresh:bool,p:Palette,hc:bool) {
    if r.w()<29 || r.h()<14 || percent>100 {return}
    let y=(r.h()-12)/2;
    let casing=r.slice_x(0,26).slice_y(y,y+12);
    let cap=r.slice_x(26,29).slice_y(y+3,y+9);
    let stroke=p.text;
    shape(dc,casing,p.panel,stroke,2,1,false);
    fill(dc,cap,stroke);
    let inside=casing.inset(2);
    let level=inside.w()*i32::from(percent)/100;
    let colour=if hc{p.text}else if fresh{p.accent}else{p.muted};
    if level>0{fill(dc,inside.slice_x(0,level),colour);}
}

/// The headset artwork stays neutral. Only the text and battery gauge use a
/// caller-supplied, bounded observation; neither the art nor the theme
/// implies charging, a radio connection or a real hardware read.
fn draw_equipment_card(dc:HDC,r:BoxRect,p:Palette,theme:AppearanceTheme,m:Motion,hc:bool,lang:UiLanguage,telemetry:&DashboardTelemetry){
    if !r.usable(){return}
    card(dc,r,p,theme,m,hc);
    let b=r.inset(8);
    let art_width=(b.w()*38/100).max(0);
    let art=b.slice_x(0,art_width);
    let content=if b.w()-art_width-4>=124 && headset_geometry(art.inset(5)).is_some(){
        draw_headset(dc,art,p,None,m,hc);
        b.slice_x(art_width+4,b.w())
    }else{b};
    // In the shorter real-mode panel leave the battery and its timestamp
    // the space formerly occupied by the duplicate "Equipamento" heading.
    let roomy=content.h()>=98;
    let mut y=0;
    if roomy{
        text(dc,content.slice_y(y,y+21),tr(lang,"Equipamento"),15,FW_SEMIBOLD as i32,p.text);
        y+=21;
    }
    text(dc,content.slice_y(y,y+19),"Fractal Scape",14,FW_SEMIBOLD as i32,p.text);
    y+=19;
    let battery_row=content.slice_y(y,y+24);
    let mut battery_label=battery_row;
    if let Some(percent)=telemetry.battery_percent{
        if battery_row.w()>=130 && battery_row.h()>=14 {
            draw_battery_icon(dc,battery_row.slice_x(0,29),percent,telemetry.fresh(),p,hc);
            battery_label=battery_row.slice_x(36,battery_row.w());
        }
    }
    let battery_ink=if telemetry.battery_percent.is_some() && telemetry.fresh(){p.text}else{p.muted};
    let size=if telemetry.battery_percent.is_some(){16}else{12};
    text(dc,battery_label,&telemetry.battery_text(lang),size,FW_SEMIBOLD as i32,battery_ink);
    y+=24;
    text(dc,content.slice_y(y,y+15),&telemetry.connection_text(lang),12,FW_NORMAL as i32,p.muted);
    y+=15;
    if content.h().saturating_sub(y)>=12{
        text(dc,content.slice_y(y,y+15),&telemetry.charging_text(lang),11,FW_NORMAL as i32,p.muted);
    }
}

/// Geometry for the independent RGB ring: twelve equally spaced points,
/// always within its square. Colours are taken from the local draft preview,
/// not generated status indicators.
fn ring_led_points(r:BoxRect)->Option<([POINT;12],i32)>{
    let size=r.w().min(r.h());
    if size<32||size>32768{return None}
    let led_r=(size/15).clamp(2,5);
    let radius=(size/2-led_r-4).max(4);
    let cx=r.left+r.w()/2;let cy=r.top+r.h()/2;
    let points=std::array::from_fn(|i|{
        let angle=std::f64::consts::TAU*i as f64/12.0-std::f64::consts::FRAC_PI_2;
        POINT{x:cx+(f64::from(radius)*angle.cos()).round() as i32,
              y:cy+(f64::from(radius)*angle.sin()).round() as i32}
    });
    Some((points,led_r))
}
fn draw_ring(dc:HDC,r:BoxRect,p:Palette,leds:[Rgb;12],m:Motion,hc:bool){
    let Some((points,led_r))=ring_led_points(r)else{return};
    let size=r.w().min(r.h());
    let rad=(size/2-4).max(2);
    let cx=r.left+r.w()/2;let cy=r.top+r.h()/2;
    let oval=BoxRect{left:cx-rad,top:cy-rad,right:cx+rad,bottom:cy+rad};
    shape(dc,oval,p.panel,if hc{p.text}else{blend(p.stroke,p.accent,0.22+0.12*m.glow)},rad,1,true);
    for (i,pt) in points.into_iter().enumerate(){
        let value=rgb_value(leds[i].r,leds[i].g,leds[i].b);
        if !hc{
            let soft=blend(p.panel,value,0.24+0.20*m.glow);
            dot(dc,pt,led_r+2,soft,soft);
        }
        dot(dc,pt,led_r,value,if hc{p.text}else{blend(value,p.text,0.22)});
    }
}
/// Read-only meter: the decimal percentage is always the exact draft value.
/// An inapplicable speed (Still effect) is shown as a dash, not a fake setting.
fn draw_meter(dc:HDC,r:BoxRect,label:&str,value:Option<u8>,p:Palette,tint:COLORREF,hc:bool,entry:f64){
    if !r.usable(){return}
    let value=value.filter(|v|*v<=100);
    let label_w=(r.w()*40/100).max(0);
    let value_w=(r.w()/4).clamp(28,36).min(r.w());
    text(dc,r.slice_x(0,label_w),label,11,FW_NORMAL as i32,p.muted);
    // NumberFlow feel: during entrance the digits roll up to the exact
    // draft value and settle on it; the settled caption is always exact.
    let shown=value.map(|v|{
        if entry>=1.0{v}else{((f64::from(v)*entry.clamp(0.0,1.0)).round() as u8).min(v)}
    });
    let caption=shown.map_or_else(||"—".into(),|v|format!("{v}%"));
    text(dc,r.slice_x(r.w()-value_w,r.w()),&caption,11,FW_SEMIBOLD as i32,p.text);
    let rail=r.slice_x(label_w+2,(r.w()-value_w-4).max(label_w+2));
    if rail.w()<8{return}
    let y=(r.top+r.h()/2).max(r.top);
    let track=BoxRect{left:rail.left,top:y-2,right:rail.right,bottom:y+3};
    shape(dc,track,if hc{p.panel}else{blend(p.panel,p.stroke,0.70)},if hc{p.text}else{p.stroke},2,1,false);
    if let Some(v)=value{
        let n=(f64::from(track.w())*f64::from(v)/100.0*entry.clamp(0.0,1.0)).round() as i32;
        if n>1{
            let filled=track.slice_x(0,n);
            shape(dc,filled,if hc{p.text}else{tint},if hc{p.text}else{tint},2,1,false);
        }
    }
}
fn draw_rgb_card(dc:HDC,r:BoxRect,p:Palette,theme:AppearanceTheme,draft:&Profile,leds:Option<[Rgb;12]>,m:Motion,hc:bool,lang:UiLanguage,entry:f64){
    if !r.usable(){return}
    card(dc,r,p,theme,m,hc);
    let b=r.inset(8);
    let ring_w=(b.w()*35/100).min(b.h()).max(0);
    let ring=b.slice_x(0,ring_w);
    let content=if ring_led_points(ring.inset(2)).is_some(){
        if let Some(colours)=leds{draw_ring(dc,ring.inset(2),p,colours,m,hc);}
        else{text(dc,ring,tr(lang,"Sem pré-visualização"),11,FW_NORMAL as i32,p.muted);}
        b.slice_x(ring_w+4,b.w())
    }else{b};
    text(dc,content.slice_y(0,22),tr(lang,"Iluminação RGB"),15,FW_SEMIBOLD as i32,p.text);
    draw_meter(dc,content.slice_y(22,39),tr(lang,"Brilho"),Some(draft.lighting.brightness),p,p.accent,hc,entry);
    let speed=draft.lighting.effect.has_speed().then_some(draft.lighting.speed);
    draw_meter(dc,content.slice_y(39,56),tr(lang,"Velocidade"),speed,p,p.secondary,hc,entry);
    // Keep the user's actual palette separate from the brightness-adjusted LED
    // ring. One or several colour swatches, depending on the selected effect.
    let swatch_row=content.slice_y(58,content.h().min(76));
    if swatch_row.h()>=8{
        let count=draft.lighting.colors.len().min(6);
        for (i,c) in draft.lighting.colors.iter().take(count).enumerate(){
            let size=swatch_row.h().min(15).min((swatch_row.w()/6).max(4));
            let x=(size+3)*i as i32;
            let col=rgb_value(c.r,c.g,c.b);
            shape(dc,swatch_row.slice_x(x,x+size),col,if hc{p.text}else{p.stroke},3,1,false);
        }
    }
}
fn draw_profiles_card(dc:HDC,r:BoxRect,p:Palette,theme:AppearanceTheme,draft:&Profile,summary:&DashboardSummary,m:Motion,hc:bool,lang:UiLanguage){
    if !r.usable(){return}
    card(dc,r,p,theme,m,hc);
    let b=r.inset(8);
    text(dc,b.slice_y(0,23),tr(lang,"Perfis e automatismos"),15,FW_SEMIBOLD as i32,p.text);
    let active=match summary.active_display(){
        Some(name)=>format!("{} · {}",tr(lang,"Perfil ativo"),name),
        None=>format!("{} · {}",tr(lang,"Rascunho local"),local_profile_label(lang,draft)),
    };
    let stripe=b.slice_y(24,43);
    if stripe.usable(){
        let tint=if hc{p.panel}else{blend(p.panel,p.accent,0.11)};
        shape(dc,stripe,tint,if hc{p.text}else{blend(p.stroke,p.accent,0.30)},7,1,false);
        text(dc,stripe.slice_x(6,stripe.w()),&active,12,FW_SEMIBOLD as i32,p.text);
    }
    let other=summary.others();
    let draft_label=format!("{} · {}",tr(lang,"Rascunho local"),local_profile_label(lang,draft));
    let distinct=summary.active().is_some_and(|name|name!=draft.name.as_str());
    let state=format!("{}: {} · {}",tr(lang,"Regras"),summary.rules_count,
        if summary.pinned{tr(lang,"Fixado")}else{tr(lang,"Não fixado")});
    if distinct && b.h()>=98{
        text(dc,b.slice_y(44,62),&draft_label,11,FW_SEMIBOLD as i32,p.muted);
        text(dc,b.slice_y(63,80),&other,11,FW_NORMAL as i32,p.muted);
        text(dc,b.slice_y(81,b.h()),&state,12,FW_NORMAL as i32,p.muted);
    }else{
        let row=if distinct{format!("{draft_label}  ·  {other}")}else{other};
        text(dc,b.slice_y(44,63),&row,11,FW_NORMAL as i32,p.muted);
        text(dc,b.slice_y(63,b.h()),&state,12,FW_NORMAL as i32,p.muted);
    }
}

/// Draw through a short-lived compatible memory bitmap to avoid flicker on
/// timer-driven repaints. All resources are released on every call; bound
/// dimensions and use a clipped direct paint fallback if allocation fails.
fn buffered(dc:HDC,rect:RECT,draw:impl Fn(HDC,BoxRect)){
    if dc.is_null(){return}
    let r=BoxRect::from_rect(rect);
    if !r.usable()||r.w()>32768||r.h()>32768{return}
    if r.w()<=4096&&r.h()<=4096&&i64::from(r.w())*i64::from(r.h())<=8_000_000 {
        let mem=unsafe{CreateCompatibleDC(dc)};
        if !mem.is_null(){
            let memory=MemoryDc(mem);
            if let Some(bitmap)=GdiObject::new(unsafe{CreateCompatibleBitmap(dc,r.w(),r.h())}){
                if let Some(_selected)=Selection::new(memory.0,bitmap.0){
                    draw(memory.0,BoxRect{left:0,top:0,right:r.w(),bottom:r.h()});
                    let ok=unsafe{BitBlt(dc,r.left,r.top,r.w(),r.h(),memory.0,0,0,SRCCOPY)};
                    if ok!=0{return}
                }
            }
        }
    }
    let Some(_saved)=SavedDc::new(dc)else{return};
    unsafe{IntersectClipRect(dc,r.left,r.top,r.right,r.bottom);}
    draw(dc,r);
}

/// Original Scape Local wordmark. The normalized mark is a headset arch
/// around an interrupted, angular S/sound path; it is not a Fractal logo
/// or an imitation of the manufacturer's artwork. No bitmap or asset file.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct BrandLayout {
    mark:BoxRect,
    word:BoxRect,
    local:BoxRect,
    word_px:i32,
    local_px:i32,
}
fn brand_layout(r:BoxRect)->BrandLayout {
    let area=r.inset((r.h()/14).clamp(1,4));
    let empty=area.empty();
    let mut out=BrandLayout{mark:empty,word:empty,local:empty,word_px:9,local_px:9};
    if !area.usable(){return out}
    let size=area.h().min(area.w());
    let top=area.top+(area.h()-size)/2;
    out.mark=BoxRect{left:area.left,top,right:area.left+size,bottom:top+size};
    let gap=(size/4).clamp(3,10);
    out.word_px=(size*4/5).clamp(9,28);
    out.local_px=(size*3/5).clamp(9,20);
    // Generous advance for the actual uppercase Segoe glyphs; where the
    // header is exceptionally small, show the mark rather than ellipsize it.
    let word_width=(out.word_px*37+9)/10;
    let local_width=(out.local_px*36+9)/10;
    let x=out.mark.right+gap;
    if size>=12&&x+word_width<=area.right {
        out.word=BoxRect{left:x,top:area.top,right:x+word_width,bottom:area.bottom};
        let second=out.word.right+gap;
        if second+local_width<=area.right{
            out.local=BoxRect{left:second,top:area.top,right:second+local_width,bottom:area.bottom};
        }
    }
    out
}
fn brand_accent(p:Palette,theme:AppearanceTheme,high_contrast:bool)->COLORREF {
    let c=if theme==AppearanceTheme::PulseControl{p.secondary}else{p.accent};
    if high_contrast||contrast_ratio(c,p.panel)<4.5{p.text}else{c}
}
fn paint_brand_mark(dc:HDC,r:BoxRect,ink:COLORREF,accent:COLORREF){
    if r.w()<7||r.h()<7{return}
    let pt=|x:i32,y:i32| POINT{
        x:r.left+((r.w()-1)*x+50)/100,
        y:r.top+((r.h()-1)*y+50)/100,
    };
    let rounded_box=|left:i32,top:i32,right:i32,bottom:i32|{
        let a=pt(left,top);let b=pt(right,bottom);
        BoxRect{left:a.x,top:a.y,right:b.x+1,bottom:b.y+1}
    };
    // Hand-drawn normalized vector contour, legible at the minimum ~19 px
    // header height and reused unchanged for all three appearance themes.
    let headband=[(14,55),(14,39),(18,28),(25,18),(36,12),(50,10),
        (64,12),(75,18),(82,28),(86,39),(86,55)].map(|(x,y)|pt(x,y));
    let stroke_width=if r.w()<14{1}else{(r.w()/10).max(2)};
    line(dc,&headband,ink,stroke_width);
    let cup_radius=(r.w()/14).max(1);
    shape(dc,rounded_box(7,51,24,85),ink,ink,cup_radius,1,false);
    shape(dc,rounded_box(76,51,93,85),ink,ink,cup_radius,1,false);
    // The asymmetric S/signal inside the headband is the distinctive mark;
    // no circular device indicator or hardware state is implied.
    let signal=[(67,29),(49,29),(40,35),(37,43),(42,49),
        (58,54),(63,60),(60,69),(51,75),(34,75)].map(|(x,y)|pt(x,y));
    line(dc,&signal,accent,(r.w()/12).max(1));
}

/// Static, theme-aware native logo for the existing header. Paints the panel
/// behind it and uses the same bounded double buffer as the dashboard and
/// preview. No animation, external asset, device access or file I/O.
pub fn paint_logo(hdc:HDC,rect:RECT,theme:AppearanceTheme,high_contrast:bool){
    let p=effective_palette(theme,high_contrast);
    let accent=brand_accent(p,theme,high_contrast);
    buffered(hdc,rect,|dc,r|{
        fill(dc,r,p.panel);
        let b=brand_layout(r);
        paint_brand_mark(dc,b.mark,p.text,accent);
        text(dc,b.word,"SCAPE",b.word_px,FW_BOLD as i32,p.text);
        text(dc,b.local,"LOCAL",b.local_px,FW_SEMIBOLD as i32,accent);
    });
}

pub fn paint_dashboard(hdc:HDC,rect:RECT,theme:AppearanceTheme,lang:UiLanguage,draft:&Profile,summary:&DashboardSummary,now_seconds:f64,
    reduced:bool,high_contrast:bool){
    let reduced=reduced||high_contrast;
    let p=effective_palette(theme,high_contrast);let m=motion(now_seconds,reduced);
    let t=if reduced||!now_seconds.is_finite(){0.0}else{now_seconds.rem_euclid(60.0) as f32};
    let leds=draft.lighting.preview(t).ok();
    let preset=draft.active_eq_slot.checked_sub(1).and_then(|i|draft.eq_presets.get(i as usize));
    let curve=preset.and_then(|eq|eq_samples(eq,101).ok()).unwrap_or_default();
    buffered(hdc,rect,|dc,r|{
        soft_background(dc,r,p,m,theme,high_contrast);
        let layout=dashboard_layout(r.rect(),theme);
        // C · Órbita: coral comet travelling the outer ring to rest.
        if theme==AppearanceTheme::SpectrumStudio&&!high_contrast{
            let cx=r.left+r.w()/2;let cy=r.top+r.h()/2;
            let rad=(r.w().min(r.h())/2-6).max(8) as f64;
            let travel=entry_progress(theme,now_seconds,reduced,0);
            let angle=-std::f64::consts::FRAC_PI_2+travel*std::f64::consts::TAU*0.75;
            for i in 0..6 {
                let a=angle-i as f64*0.05;
                let pt=POINT{x:cx+(rad*a.cos()).round() as i32,y:cy+(rad*a.sin()).round() as i32};
                let g=blend(p.background,p.secondary,0.85-0.13*i as f32);
                dot(dc,pt,(5-i/2).max(2),g,g);
            }
        }
        // Entrance: cards rise/settle with the theme's motion language.
        let rise=|b:BoxRect,i:usize|{
            let e=entry_progress(theme,now_seconds,reduced,i+1);
            let dy=((1.0-e.clamp(0.0,1.15))*14.0).round() as i32;
            BoxRect{top:b.top+dy,bottom:b.bottom+dy,..b}
        };
        let h=layout.header;
        let title_width=(h.w()*58/100).max(0);
        text(dc,h.slice_x(0,title_width),theme_name(theme,lang),22,FW_BOLD as i32,p.text);
        text(dc,h.slice_x(title_width+3,h.w()),tr(lang,"Pré-visualização local"),12,FW_SEMIBOLD as i32,p.muted);
        draw_equipment_card(dc,rise(layout.headset,0),p,theme,m,high_contrast,lang,&summary.telemetry);
        draw_eq_card(dc,rise(layout.equalizer,1),p,theme,&curve,preset,m,high_contrast,lang);
        let meter_entry=entry_progress(theme,now_seconds,reduced,2);
        draw_rgb_card(dc,rise(layout.rgb,2),p,theme,draft,leds,m,high_contrast,lang,meter_entry);
        draw_profiles_card(dc,rise(layout.status,3),p,theme,draft,summary,m,high_contrast,lang);
    });
}

/// Compact previews keep the samples, not the decorative labels. This also
/// handles a narrow combined pane without silently dropping the LEDs.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct CompactPreviewLayout{rgb:BoxRect,eq:BoxRect}
fn requires_compact_preview(r:BoxRect,has_leds:bool,has_eq:bool)->bool{
    r.h()<88||r.w()<112||(has_leds&&has_eq&&r.w()<260)
}
fn compact_preview_layout(r:BoxRect,has_leds:bool,has_eq:bool)->CompactPreviewLayout{
    let empty=r.empty();
    match (has_leds,has_eq){
        (true,true) if r.w()>=100=>{
            let gap=4;
            let x=(r.w()-gap)*43/100;
            CompactPreviewLayout{rgb:r.slice_x(0,x),eq:r.slice_x(x+gap,r.w())}
        }
        (true,true)=>{
            let gap=4.min(r.h());
            let y=(r.h()-gap)/2;
            CompactPreviewLayout{rgb:r.slice_y(0,y),eq:r.slice_y(y+gap,r.h())}
        }
        (true,false)=>CompactPreviewLayout{rgb:r,eq:empty},
        (false,true)=>CompactPreviewLayout{rgb:empty,eq:r},
        _=>CompactPreviewLayout{rgb:empty,eq:empty},
    }
}
/// When there is not enough vertical room for the original headset outline,
/// two rows of six equally spaced LED samples retain all twelve colours.
fn compact_led_points(r:BoxRect)->Option<([POINT;12],i32)>{
    if r.w()<24||r.h()<8{return None}
    let radius=(r.w()/6).min(r.h()/2).div_euclid(4).clamp(1,5);
    let points=std::array::from_fn(|i|{
        let column=(i%6) as i32;
        let row=(i/6) as i32;
        r.xy((2*column+1)*r.w()/12,(2*row+1)*r.h()/4)
    });
    Some((points,radius))
}
fn draw_compact_rgb(dc:HDC,r:BoxRect,p:Palette,theme:AppearanceTheme,colours:[Rgb;12],m:Motion,hc:bool){
    if !r.usable(){return}
    card(dc,r,p,theme,m,hc);
    // More then 56 px of art area permits the original headset schematic.
    if headset_geometry(r.inset(5)).is_some(){
        draw_headset(dc,r,p,Some(colours),m,hc);
    }else if let Some((points,radius))=compact_led_points(r.inset(3)){
        for (i,point) in points.into_iter().enumerate(){
            let c=colours[i];
            let value=rgb_value(c.r,c.g,c.b);
            dot(dc,point,radius,value,if hc{p.text}else{blend(value,p.text,0.28)});
        }
    }
}
fn draw_compact_eq(dc:HDC,r:BoxRect,p:Palette,theme:AppearanceTheme,curve:&[f32],m:Motion,hc:bool){
    if !r.usable(){return}
    let Some(limit)=curve_limit(curve)else{return};
    card(dc,r,p,theme,m,hc);
    let plot=r.inset(if r.h()<24||r.w()<40{2}else{7});
    let points=curve_points(plot,curve,limit);
    if points.len()<2{return}
    let Some(_clip)=SavedDc::new(dc)else{return};
    unsafe{IntersectClipRect(dc,plot.left,plot.top,plot.right,plot.bottom);}
    let grid=if hc{p.text}else{blend(p.panel,p.stroke,0.70)};
    for hz in [100.0f32,1000.0,10000.0]{
        let x=freq_pos(plot,hz);
        stroke(dc,x,plot.top,x,plot.bottom-1,grid,1);
    }
    let y=gain_pos(plot,0.0,limit);
    stroke(dc,plot.left,y,plot.right-1,y,grid,1);
    let trace=if hc{p.text}else{p.accent};
    if !hc&&plot.h()>=16{line(dc,&points,blend(p.panel,trace,0.23+0.12*m.glow),4);}
    line(dc,&points,trace,if plot.h()<12{1}else{2});
}

/// Draw the pane's supplied, locally computed LED samples and exact curve.
/// No temporal displacement is ever applied to the curve. The LED colours
/// are the caller's samples, not a fictional live hardware indicator.
pub fn paint_preview(hdc:HDC,rect:RECT,theme:AppearanceTheme,lang:UiLanguage,leds:Option<[Rgb;12]>,curve:&[f32],
    now_seconds:f64,reduced:bool,high_contrast:bool){
    let p=effective_palette(theme,high_contrast);let m=motion(now_seconds,reduced||high_contrast);
    buffered(hdc,rect,|dc,r|{
        fill(dc,r,p.background);
        let body=r.inset(3);
        let has_eq=curve_limit(curve).is_some();
        if (leds.is_some()||has_eq)&&requires_compact_preview(body,leds.is_some(),has_eq){
            let layout=compact_preview_layout(body,leds.is_some(),has_eq);
            if let Some(colours)=leds{draw_compact_rgb(dc,layout.rgb,p,theme,colours,m,high_contrast);}
            if has_eq{draw_compact_eq(dc,layout.eq,p,theme,curve,m,high_contrast);}
            return;
        }
        match (leds,has_eq){
            (Some(colours),true) if body.w()>=260=>{
                let x=(body.w()-8)*46/100;
                draw_headset_card(dc,body.slice_x(0,x),p,theme,Some(colours),m,high_contrast,lang);
                draw_eq_card(dc,body.slice_x(x+8,body.w()),p,theme,curve,None,m,high_contrast,lang);
            }
            (_,true)=>draw_eq_card(dc,body,p,theme,curve,None,m,high_contrast,lang),
            (Some(colours),false)=>draw_headset_card(dc,body,p,theme,Some(colours),m,high_contrast,lang),
            (None,false)=>{
                card(dc,body,p,theme,m,high_contrast);
                text(dc,body.inset(10),tr(lang,"Sem pré-visualização"),12,FW_NORMAL as i32,p.muted);
            }
        }
    });
}

#[cfg(test)]
mod tests{
    use super::*;
    fn rect(w:i32,h:i32)->RECT{RECT{left:17,top:31,right:17+w,bottom:31+h}}
    fn inside(outer:BoxRect,inner:BoxRect)->bool{
        inner.left>=outer.left&&inner.right<=outer.right&&inner.top>=outer.top&&inner.bottom<=outer.bottom
        &&inner.left<=inner.right&&inner.top<=inner.bottom
    }
    fn overlap(a:BoxRect,b:BoxRect)->bool{
        a.usable()&&b.usable()&&a.left<b.right&&b.left<a.right&&a.top<b.bottom&&b.top<a.bottom
    }
    fn themes()->[AppearanceTheme;3]{
        [AppearanceTheme::AuroraGlass,AppearanceTheme::SpectrumStudio,AppearanceTheme::PulseControl]
    }

    #[test]
    fn brand_logo_layout_scales_without_clipping_or_overlap(){
        for (w,h) in [(1,1),(12,12),(90,18),(118,19),(180,26),(300,52),(400,90)]{
            let bounds=BoxRect::from_rect(rect(w,h));
            let b=brand_layout(bounds);
            assert!(inside(bounds,b.mark)&&inside(bounds,b.word)&&inside(bounds,b.local));
            assert!(!overlap(b.mark,b.word)&&!overlap(b.mark,b.local)&&!overlap(b.word,b.local));
            if w>=118&&h>=19{assert!(b.mark.usable()&&b.word.usable()&&b.local.usable());}
        }
    }
    #[test]
    fn brand_logo_uses_readable_theme_and_high_contrast_inks(){
        for theme in themes(){
            let p=palette(theme);
            assert!(contrast_ratio(p.text,p.panel)>=4.5);
            assert!(contrast_ratio(brand_accent(p,theme,false),p.panel)>=4.5);
            assert_eq!(brand_accent(p,theme,true),p.text);
        }
    }
    #[test]
    fn exact_palette_colours_and_contrast(){
        assert_eq!(colour(0x123456),0x563412);
        let [a,s,p]=themes().map(palette);
        // B · Aurora Viva, C · Órbita, A · Noir Instrumento.
        assert_eq!((a.background,a.panel,a.accent,a.secondary,a.tertiary,a.radius),
            (colour(0x0E1420),colour(0x1A2436),colour(0x6EE7D8),colour(0x8B7CFF),colour(0xFF7AC6),20));
        assert_eq!((s.background,s.panel,s.accent,s.secondary,s.tertiary),
            (colour(0xF7F3EC),colour(0xFFFFFF),colour(0x0E6B7A),colour(0xFF7A59),colour(0xF2B544)));
        assert_eq!((p.background,p.panel,p.accent,p.secondary,p.tertiary,p.radius),
            (colour(0x0A0A0B),colour(0x141416),colour(0xFFFFFF),colour(0xFF5C39),colour(0xFF5C39),10));
        assert_eq!(theme_name(AppearanceTheme::PulseControl,UiLanguage::PtPt),"Noir Instrumento");
        assert_eq!(theme_name(AppearanceTheme::AuroraGlass,UiLanguage::PtPt),"Aurora Viva");
        assert_eq!(theme_name(AppearanceTheme::SpectrumStudio,UiLanguage::PtPt),"Órbita");
        assert_eq!(theme_name(AppearanceTheme::PulseControl,UiLanguage::En),"Noir Instrument");
        assert_eq!(theme_name(AppearanceTheme::AuroraGlass,UiLanguage::En),"Vivid Aurora");
        assert_eq!(theme_name(AppearanceTheme::SpectrumStudio,UiLanguage::En),"Orbit");
        for theme in themes() {
            let c=palette(theme);
            for surface in [c.panel,c.background,c.sidebar,c.button,c.hover] {
                assert!(contrast_ratio(c.text,surface)>4.5);
                assert!(contrast_ratio(c.muted,surface)>4.5);
            }
            for fill in [c.accent,c.secondary,c.tertiary] {assert!(contrast_ratio(ink_on(fill),fill)>=4.5);}
        }
    }
    #[test]
    fn four_card_bento_layouts_are_non_overlapping_and_ordered(){
        for theme in themes() {
            for (w,h) in [(40,30),(240,110),(620,275),(824,278),(824,305),(1024,600)]{
                let r=rect(w,h);let outer=BoxRect::from_rect(r);let l=dashboard_layout(r,theme);
                let boxes=[l.header,l.headset,l.equalizer,l.rgb,l.status];
                for (i,a) in boxes.iter().enumerate() {
                    assert!(inside(outer,*a),"{theme:?} {w} {h} {a:?}");
                    for b in &boxes[i+1..]{assert!(!overlap(*a,*b));}
                }
                if w>=620 && h>=275{
                    assert!(boxes.iter().all(|b|b.usable()));
                    assert!(l.headset.bottom<l.rgb.top && l.equalizer.bottom<l.status.top);
                }
            }
        }
        let a=dashboard_layout(rect(824,278),AppearanceTheme::AuroraGlass);
        let s=dashboard_layout(rect(824,278),AppearanceTheme::SpectrumStudio);
        assert!(a.headset.right<a.equalizer.left && a.rgb.right<a.status.left);
        assert!(s.equalizer.right<s.headset.left && s.status.right<s.rgb.left);
        let p=dashboard_layout(rect(824,278),AppearanceTheme::PulseControl);
        assert!(p.headset.right<p.equalizer.left && p.rgb.right<p.status.left);
        assert!(p.equalizer.w()>p.headset.w() && p.rgb.w()>p.status.w());
    }
    #[test]
    fn rgb_ring_and_local_profile_summary_are_factual(){
        for (w,h) in [(62,84),(90,72),(120,120)]{
            let area=BoxRect::from_rect(rect(w,h));
            let (points,radius)=ring_led_points(area).unwrap();
            assert!((1..=5).contains(&radius));
            for (i,pt) in points.iter().enumerate(){
                assert!((area.left..area.right).contains(&pt.x));
                assert!((area.top..area.bottom).contains(&pt.y));
                assert!(points[..i].iter().all(|p|p.x!=pt.x||p.y!=pt.y));
            }
        }
        let mut s=DashboardSummary{profiles:vec!["Local A".into(),"Local B".into(),"Local C".into(),"Local D".into()],selected_index:1,rules_count:3,pinned:true,..Default::default()};
        assert_eq!(s.active(),Some("Local B"));
        assert_eq!(s.active_display(),Some("Local B"));
        assert_eq!(s.others(),"Local A · Local C · +1");
        s.display_profiles=vec!["Display A".into(),"Display B".into(),"Display A".into(),"Display D".into()];
        assert_eq!(s.active(),Some("Local B")); // identity unchanged
        assert_eq!(s.active_display(),Some("Display B"));
        assert_eq!(s.others(),"Display A · Display A · +1"); // identical labels do not collapse entries
        s.display_profiles[1].clear();
        assert_eq!(s.active_display(),Some("Local B")); // empty label fallback
        s.display_profiles.pop();
        assert_eq!(s.others(),"Local A · Local C · +1"); // incomplete summary fallback
        s.selected_index=99;
        assert_eq!(s.active(),None);
        assert_eq!(s.others(),"Local A · Local B · +2");
        assert_eq!((s.rules_count,s.pinned),(3,true));
    }
    #[test]
    fn dashboard_telemetry_only_observed_and_ages_without_claiming_current_state(){
        use crate::mic::HeadsetStatus;
        let mut status=HeadsetStatus{connected:Some(true),battery_percent:Some(73),..Default::default()};
        let pt=UiLanguage::PtPt;
        let en=UiLanguage::En;
        for (open,busy,age) in [(false,false,Some(0)),(true,true,Some(0)),(true,false,None)]{
            let d=DashboardTelemetry::from_live_read(open,busy,&status,age);
            assert_eq!(d,DashboardTelemetry::default());
            assert_eq!(d.battery_text(pt),"Bateria desconhecida");
        }
        let fresh=DashboardTelemetry::from_live_read(true,false,&status,Some(3));
        assert_eq!(fresh.battery_text(pt),"73% · bateria");
        assert_eq!(fresh.battery_text(en),"73% · battery");
        assert_eq!(fresh.connection_text(pt),loc_fmt(pt,"Ligado (lido há {0}s)",&["3"]));
        assert_eq!(fresh.charging_text(pt),"Carregamento: Desconhecido");
        let stale=DashboardTelemetry::from_live_read(true,false,&status,Some(DASHBOARD_STATUS_FRESH_SECONDS+1));
        assert!(!stale.fresh());
        assert_eq!(stale.battery_text(pt),"73% · última leitura");
        assert_eq!(stale.battery_text(en),"73% · last reading");
        assert_eq!(stale.connection_text(pt),loc_fmt(pt,"Leitura antiga ({0}s)",&["31"]));
        for valid in [0,100]{
            status.battery_percent=Some(valid);
            let d=DashboardTelemetry::from_live_read(true,false,&status,Some(0));
            assert_eq!(d.battery_percent,Some(valid));
        }
        status.battery_percent=Some(101);
        assert!(DashboardTelemetry::from_live_read(true,false,&status,Some(0)).battery_percent.is_none());
        status.battery_percent=Some(73);
        status.charging=Some(true);
        for connected in [None,Some(false)]{
            status.connected=connected;
            let d=DashboardTelemetry::from_live_read(true,false,&status,Some(0));
            assert!(d.battery_percent.is_none()&&d.charging.is_none());
        }
        status.connected=Some(true);
        let d=DashboardTelemetry::from_live_read(true,false,&status,Some(31));
        assert_eq!(d.charging_text(pt),"Carregamento: Desconhecido");
        assert_eq!(DashboardTelemetry::from_live_read(true,false,&status,Some(0)).charging_text(pt),"Carregamento: Sim");
    }
    #[test]
    fn animation_is_deterministic_bounded_and_can_stop(){
        assert_eq!(motion(0.0,true),motion(100.0,true));
        assert_eq!(motion(f64::NAN,false),motion(0.0,true));
        assert_ne!(motion(0.0,false),motion(2.0,false));
        assert_eq!(motion(1.0,false),motion(9.0,false));
        for t in [-f64::MAX,-0.5,0.0,2.0,100.0,f64::MAX]{
            let m=motion(t,false);assert!((0.0..=1.0).contains(&m.phase));
            assert!((0.0..=1.0).contains(&m.glow));assert!((0.0..=1.0).contains(&m.sweep));
            assert!((-1.0..=1.0).contains(&m.float));
        }
    }
    #[test]
    fn all_twelve_led_points_are_distinct_and_inside_the_cups(){
        for (w,h) in [(90,70),(180,128),(350,220)]{
            let bounds=BoxRect::from_rect(rect(w,h));let g=headset_geometry(bounds).unwrap();
            for (i,point) in g.leds.iter().enumerate(){
                let cup=g.cups[i/6];assert!(inside(bounds,cup));
                assert!((cup.left..cup.right).contains(&point.x));
                assert!((cup.top..cup.bottom).contains(&point.y));
                assert!(g.leds[..i].iter().all(|other|other.x!=point.x||other.y!=point.y));
            }
        }
        assert!(headset_geometry(BoxRect::from_rect(rect(15,9))).is_none());
    }
    #[test]
    fn curve_uses_actual_draft_response_and_log_axis(){
        let presets=crate::eq::factory_presets();
        let flat=eq_samples(&presets[0],101).unwrap();
        assert!(flat.iter().all(|db|db.abs()<1e-5));
        let shaped=eq_samples(&presets[1],101).unwrap();
        assert!(shaped.iter().any(|v|v.abs()>0.05));
        for (i,v) in shaped.iter().enumerate(){
            let hz=(20.0f64*1000.0f64.powf(i as f64/100.0)).clamp(20.0,20_000.0);
            assert!((*v-presets[1].response_db(hz as f32).unwrap()).abs()<1e-5);
        }
        let axis=BoxRect::from_rect(rect(250,110));let lim=curve_limit(&flat).unwrap();
        let points=curve_points(axis,&flat,lim);
        assert!(points.iter().all(|p|(p.y-points[0].y).abs()<=1));
        assert_eq!(points[0].x,axis.left);
        assert_eq!(points.last().unwrap().x,axis.right-1);
        assert!(freq_pos(axis,100.0)<freq_pos(axis,1000.0));
        assert!(curve_limit(&[0.0,f32::NAN]).is_none());
    }

    #[test]
    fn easing_and_spring_are_bounded_and_settle(){
        assert_eq!(cubic_bezier(0.22,1.0,0.36,1.0,0.0),0.0);
        assert_eq!(cubic_bezier(0.22,1.0,0.36,1.0,1.0),1.0);
        assert_eq!(cubic_bezier(0.22,1.0,0.36,1.0,f64::NAN),1.0);
        let mut last=0.0;
        for i in 0..=20 {
            let v=cubic_bezier(0.22,1.0,0.36,1.0,i as f64/20.0);
            assert!(v>=last-1e-9&&v<=1.0);
            last=v;
        }
        assert_eq!(ease_out_back(0.0),0.0);
        assert!((ease_out_back(1.0)-1.0).abs()<1e-9);
        assert!(ease_out_back(0.8)>1.0); // small overshoot, by design
        assert_eq!(spring_progress(0.0,90.0,13.0),0.0);
        assert_eq!(spring_progress(5.0,90.0,13.0),1.0);
        assert_eq!(spring_progress(f64::NAN,90.0,13.0),0.0);
        for t in [0.05,0.1,0.2,0.4,0.8] {
            let v=spring_progress(t,90.0,13.0);
            assert!(v.is_finite()&&(-0.2..=1.2).contains(&v));
        }
        for theme in themes() {
            assert_eq!(entry_progress(theme,0.0,true,0),1.0);
            assert_eq!(entry_progress(theme,10.0,false,3),1.0);
        }
    }
    #[test]
    fn compact_preview_preserves_both_data_sets_in_a_short_or_narrow_pane(){
        for (w,h) in [(700,73),(160,73),(80,73),(100,160),(55,38)]{
            let area=BoxRect::from_rect(rect(w,h)).inset(3);
            assert!(requires_compact_preview(area,true,true));
            let layout=compact_preview_layout(area,true,true);
            assert!(inside(area,layout.rgb)&&inside(area,layout.eq));
            assert!(layout.rgb.usable()&&layout.eq.usable()&&!overlap(layout.rgb,layout.eq));
            let (leds,_)=compact_led_points(layout.rgb.inset(3)).unwrap();
            assert_eq!(leds.len(),12);
            for (i,pt) in leds.iter().enumerate(){
                assert!(leds[..i].iter().all(|other|other.x!=pt.x||other.y!=pt.y));
            }
            let samples=eq_samples(&crate::eq::factory_presets()[1],101).unwrap();
            let plot=layout.eq.inset(if layout.eq.h()<24||layout.eq.w()<40{2}else{7});
            let points=curve_points(plot,&samples,curve_limit(&samples).unwrap());
            assert_eq!(points.len(),samples.len());
            assert_eq!(points[0].x,plot.left);
            assert_eq!(points.last().unwrap().x,plot.right-1);
        }
        let short=BoxRect::from_rect(rect(700,73)).inset(3);
        assert!(requires_compact_preview(short,false,true));
        assert_eq!(compact_preview_layout(short,false,true).eq,short);
        assert_eq!(compact_preview_layout(short,true,false).rgb,short);
        assert!(!requires_compact_preview(BoxRect::from_rect(rect(600,180)),true,true));
    }
}
