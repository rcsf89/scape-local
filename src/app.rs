//! Local profile management. Hardware access is opt-in and never occurs during tests.
use crate::{eq::{self, EqPreset}, rgb::{self,LightingSettings}, mic::{self, MicSettings, HeadsetStatus}, transport::{self,LiveTransport,LivePermit}};
use serde::{Deserialize,Serialize};
use crate::locale::{tr,fmt as localized_fmt,notice as localized_notice};
use std::{fs,io::{Read,Write},path::{Path,PathBuf},time::{Duration,Instant},sync::{Arc,atomic::{AtomicBool,Ordering}}};

// The transport owns the build-wide, fail-closed hardware gate.
use crate::transport::LIVE_BUILD_ENABLED;
const MAX_PROFILES:usize=64;
const MAX_RULES:usize=128;
const MAX_HISTORY:usize=32;
const MAX_FILE:u64=2_000_000;

/// Presentation only; these choices are not headset settings or EQ profiles.
#[derive(Debug,Clone,Copy,PartialEq,Eq,Default,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum AppearanceTheme {
    #[default]
    AuroraGlass,
    SpectrumStudio,
    PulseControl,
}
impl AppearanceTheme {
    pub const ALL:[Self;3]=[Self::AuroraGlass,Self::SpectrumStudio,Self::PulseControl];
    pub fn label(self)->&'static str{match self{
        Self::AuroraGlass=>"Aurora Viva",
        Self::SpectrumStudio=>"Órbita",
        Self::PulseControl=>"Noir Instrumento",
    }}
}

/// Interface language only: the user's named profiles and hardware settings
/// remain in their original representation when switching language.
#[derive(Debug,Clone,Copy,PartialEq,Eq,Default,Serialize,Deserialize)]
pub enum UiLanguage {
    #[default]
    #[serde(rename="pt-PT")] PtPt,
    #[serde(rename="en")] En,
    #[serde(rename="de")] De,
    #[serde(rename="es")] Es,
    #[serde(rename="it")] It,
    #[serde(rename="fr")] Fr,
}
impl UiLanguage {
    pub const ALL:[Self;6]=[Self::PtPt,Self::En,Self::De,Self::Es,Self::It,Self::Fr];
    pub fn code(self)->&'static str{match self{
        Self::PtPt=>"pt-PT",Self::En=>"en",Self::De=>"de",
        Self::Es=>"es",Self::It=>"it",Self::Fr=>"fr",
    }}
    /// Endonyms intentionally do not change with the selected language.
    pub fn label(self)->&'static str{match self{
        Self::PtPt=>"Português (Portugal)",Self::En=>"English",Self::De=>"Deutsch",
        Self::Es=>"Español",Self::It=>"Italiano",Self::Fr=>"Français",
    }}
}
/// Global local UI preferences; never included in an exported headset profile.
#[derive(Debug,Clone,Copy,PartialEq,Eq,Serialize,Deserialize)]
#[serde(default,deny_unknown_fields)]
pub struct AppearancePrefs {
    pub theme:AppearanceTheme,
    pub animations:bool,
    pub language:UiLanguage,
}
impl Default for AppearancePrefs{
    fn default()->Self{Self{theme:AppearanceTheme::AuroraGlass,animations:true,language:UiLanguage::PtPt}}
}
// Distinguish an old backup with no field from malformed explicit null/values.
fn deserialize_appearance<'de,D:serde::Deserializer<'de>>(d:D)->Result<Option<AppearancePrefs>,D::Error>{
    AppearancePrefs::deserialize(d).map(Some)
}

#[derive(Debug,Clone,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub name:String,
    pub lighting:LightingSettings,
    pub eq_presets:[EqPreset;3],
    pub active_eq_slot:u8,
    pub mic:MicSettings,
}
impl Default for Profile {
    fn default()->Self { Self{name:"Equilibrado".into(),lighting:LightingSettings::default(),eq_presets:eq::factory_presets(),active_eq_slot:1,mic:MicSettings::default()} }
}
impl Profile {
    pub fn validate(&self)->Result<(),String> {
        validate_name(&self.name)?;
        if !(1..=3).contains(&self.active_eq_slot){return Err("O perfil de EQ deve estar entre 1 e 3.".into())}
        self.lighting.validate()?;
        for p in &self.eq_presets {p.validate()?;}
        self.mic.validate()?;
        Ok(())
    }
}
#[derive(Debug,Clone,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppRule {pub executable:String,pub profile_index:usize}
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
struct Store {
    version:u32, profiles:Vec<Profile>, rules:Vec<AppRule>, selected_index:usize,
    auto_profiles:bool, low_battery_threshold:u8, critical_battery_threshold:u8,
    #[serde(default)] history:Vec<Profile>,
    // Absent vector on older local backups: restore a draft without guessing its base.
    #[serde(default)] history_selected:Vec<Option<String>>,
    #[serde(default)] draft:Option<Profile>,
    #[serde(default)] manual_override:bool,
    #[serde(default,deserialize_with="deserialize_appearance",skip_serializing_if="Option::is_none")]
    appearance:Option<AppearancePrefs>,
}
impl Store {
    fn validate(&self)->Result<(),String>{
        if self.version!=1{return Err("Versão de configuração não suportada.".into())}
        if self.profiles.is_empty() || self.profiles.len()>MAX_PROFILES || self.selected_index>=self.profiles.len(){return Err("Lista de perfis inválida.".into())}
        for (i,p) in self.profiles.iter().enumerate(){p.validate()?;if self.profiles[..i].iter().any(|q|ordinal_eq(&q.name,&p.name)){return Err("Nomes de perfil duplicados.".into())}}
        if self.rules.len()>MAX_RULES{return Err("Demasiadas regras.".into())}
        for (i,r) in self.rules.iter().enumerate(){validate_executable(&r.executable)?;if r.profile_index>=self.profiles.len() || self.rules[..i].iter().any(|q|ordinal_eq(&q.executable,&r.executable)){return Err("Regra inválida ou duplicada.".into())}}
        if !(1..=99).contains(&self.low_battery_threshold) || self.critical_battery_threshold==0 || self.critical_battery_threshold>=self.low_battery_threshold{return Err("Limiares de bateria inválidos.".into())}
        if self.history.len()>MAX_HISTORY{return Err("Histórico demasiado longo.".into())}
        for p in &self.history {p.validate()?;}
        if !self.history_selected.is_empty() && self.history_selected.len()!=self.history.len(){return Err("Histórico com referências de perfil inconsistentes.".into())}
        for name in self.history_selected.iter().flatten(){
            validate_name(name)?;if !self.profiles.iter().any(|p|ordinal_eq(&p.name,name)){return Err("Histórico associado a perfil inexistente.".into())}
        }
        if let Some(p)=&self.draft{p.validate()?;}
        Ok(())
    }
}
pub struct AppState {
    pub draft:Profile, pub profiles:Vec<Profile>, pub rules:Vec<AppRule>, pub selected_index:usize,
    pub status:HeadsetStatus, pub auto_profiles:bool, pub low_battery_threshold:u8, pub critical_battery_threshold:u8,
    history:Vec<Profile>, history_selected:Vec<Option<String>>,
    config_path:Option<PathBuf>, _config_lock:Option<fs::File>, recovery_notice:Option<String>,
    live:Option<LiveTransport>, live_pid:Option<u16>, manual_override:bool,
    hardware_candidate:bool, hardware_busy:bool, last_status_read:Option<Instant>,
    first_live_failure:Option<LiveFailure>,latest_live_failure:Option<LiveFailure>,
    last_auto_match:Option<String>, simulated_applies:u64,
    appearance:AppearancePrefs,
}
impl Default for AppState {fn default()->Self{Self::new()}}
impl AppState {
    pub fn new()->Self {
        let p=Profile::default();
        let mut game=p.clone();game.name="Jogos".into();game.active_eq_slot=2;
        let mut music=p.clone();music.name="Música".into();music.active_eq_slot=3;
        Self{draft:p.clone(),profiles:vec![p,game,music],rules:Vec::new(),selected_index:0,status:HeadsetStatus::default(),auto_profiles:false,low_battery_threshold:20,critical_battery_threshold:10,history:Vec::new(),history_selected:Vec::new(),config_path:None,_config_lock:None,recovery_notice:None,live:None,live_pid:None,manual_override:false,hardware_candidate:false,hardware_busy:false,last_status_read:None,first_live_failure:None,latest_live_failure:None,last_auto_match:None,simulated_applies:0,appearance:AppearancePrefs::default()}
    }
    fn store(&self)->Store{
        Store{version:1,profiles:self.profiles.clone(),rules:self.rules.clone(),selected_index:self.selected_index,auto_profiles:self.auto_profiles,low_battery_threshold:self.low_battery_threshold,critical_battery_threshold:self.critical_battery_threshold,history:self.history.clone(),history_selected:self.history_selected.clone(),draft:Some(self.draft.clone()),manual_override:self.manual_override,appearance:Some(self.appearance)}
    }
    fn install_store(&mut self,s:Store){
        self.disconnect_live();
        self.profiles=s.profiles;self.rules=s.rules;self.selected_index=s.selected_index;self.draft=s.draft.unwrap_or_else(||self.profiles[self.selected_index].clone());
        self.auto_profiles=s.auto_profiles;self.low_battery_threshold=s.low_battery_threshold;self.critical_battery_threshold=s.critical_battery_threshold;self.history=s.history;
        self.history_selected=if s.history_selected.is_empty(){vec![None;self.history.len()]}else{s.history_selected};
        self.manual_override=s.manual_override;self.last_auto_match=None;
        // A missing appearance on a legacy backup is not consent to change it.
        // On startup the fresh AppState already supplies Aurora Glass by default.
        if let Some(prefs)=s.appearance{self.appearance=prefs;}
    }
    pub fn load_default()->Result<Self,String>{
        let exe=std::env::current_exe().map_err(|e|format!("Não foi possível localizar a aplicação: {e}"))?;
        Self::load_from_path(exe.with_file_name("scape-local-data.json"))
    }
    /// Only the distinct, feature-gated live binary calls this entry point.
    /// It never reads or overwrites the simulator's library or lock file.
    pub(crate) fn load_live_candidate()->Result<Self,String>{
        if !LIVE_BUILD_ENABLED{return Err("Candidato real indisponível nesta compilação.".into())}
        let exe=std::env::current_exe().map_err(|e|format!("Não foi possível localizar a aplicação: {e}"))?;
        let mut state=Self::load_from_path(exe.with_file_name("scape-local-live-data.json"))?;
        state.hardware_candidate=true;
        Ok(state)
    }
    pub fn hardware_candidate(&self)->bool{LIVE_BUILD_ENABLED&&self.hardware_candidate}
    pub fn hardware_busy(&self)->bool{self.hardware_busy}
    pub(crate) fn hardware_poisoned(&self)->bool{self.hardware_candidate()&&LiveTransport::process_poisoned()}
    pub(crate) fn first_live_failure_text(&self)->Option<String>{self.first_live_failure.as_ref().map(|f|f.describe(self.language()))}
    pub(crate) fn latest_live_failure_text(&self)->Option<String>{self.latest_live_failure.as_ref().map(|f|f.describe(self.language()))}
    pub fn last_status_age_seconds(&self)->Option<u64>{self.last_status_read.map(|t|t.elapsed().as_secs())}
    fn load_from_path(path:PathBuf)->Result<Self,String>{
        let mut s=Self::new();
        s._config_lock=Some(lock_store(&path)?);
        // Missing data is a new library; an unreadable/corrupt existing file is
        // never mistaken for a missing one and never overwritten by defaults.
        let loaded:Result<Option<Store>,String> = match fs::symlink_metadata(&path){
            Ok(m) if regular_file(&m)=>read_json(&path).and_then(|d:Store|{d.validate()?;Ok(Some(d))}),
            Ok(_)=>Err("O ficheiro de configuração não é um ficheiro normal.".into()),
            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(None),
            Err(e)=>Err(format!("Não foi possível verificar a configuração: {e}")),
        };
        match loaded {
            Ok(Some(d))=>s.install_store(d),
            // Public distribution starts in English only on a truly new
            // local library. Existing preferences, legacy and recovery
            // semantics are deliberately unchanged.
            Ok(None)=>s.set_language(UiLanguage::En),
            Err(_)=>s.recovery_notice=Some("Sessão de recuperação: configuração local inválida ou ilegível. O original foi preservado; as alterações desta sessão não são persistidas. Podes exportar uma cópia para outro ficheiro.".into()),
        }
        s.config_path=Some(path);Ok(s)
    }
    pub fn storage_recovery_notice(&self)->Option<&str>{self.recovery_notice.as_deref()}
    pub fn appearance(&self)->AppearancePrefs{self.appearance}
    /// Update presentation in memory; explicit persist() uses the existing lock,
    /// atomic file replacement, and invalid-configuration protection.
    pub fn set_appearance(&mut self,prefs:AppearancePrefs){self.appearance=prefs;}
    pub fn set_theme(&mut self,theme:AppearanceTheme){self.appearance.theme=theme;}
    pub fn set_animations(&mut self,enabled:bool){self.appearance.animations=enabled;}
    pub fn language(&self)->UiLanguage{self.appearance.language}
    pub fn set_language(&mut self,language:UiLanguage){self.appearance.language=language;}
    /// A preference-only transaction. Do not mark the current draft/history
    /// as saved just because the user selected another visual theme/language.
    pub fn persist_appearance(&self)->Result<(),String>{
        if let Some(notice)=self.storage_recovery_notice(){return Err(notice.to_owned())}
        if self._config_lock.is_none(){return Err("Armazenamento não configurado nesta sessão de teste.".into())}
        let path=self.config_path.as_ref().ok_or("Armazenamento não configurado nesta sessão de teste.")?;
        let mut stored:Store=match fs::symlink_metadata(path){
            // read_json also validates size, regular-file status, and JSON format.
            Ok(_)=>read_json(path)?,
            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Self::new().store(),
            Err(e)=>return Err(format!("Não foi possível verificar a configuração: {e}")),
        };
        stored.validate()?;stored.appearance=Some(self.appearance);write_json(path,&stored)
    }
    fn push_history(&mut self,p:Profile){
        let selected=self.profiles.get(self.selected_index).map(|p|p.name.clone());
        self.push_history_entry(p,selected);
    }
    fn push_history_entry(&mut self,p:Profile,selected:Option<String>){
        while self.history.len()>=MAX_HISTORY{self.history.remove(0);self.history_selected.remove(0);}
        self.history.push(p);self.history_selected.push(selected);
    }
    pub fn replace_draft(&mut self,next:Profile)->Result<(),String>{
        next.validate()?;if next!=self.draft{self.push_history(self.draft.clone());self.draft=next;}Ok(())
    }
    pub fn select_profile(&mut self,index:usize)->Result<(),String>{
        self.select_local(index)?;
        if self.auto_profiles {self.set_manual_override(true);} Ok(())
    }
    pub fn set_manual_override(&mut self,pinned:bool){self.manual_override=pinned;self.last_auto_match=None;}
    pub fn manual_override(&self)->bool{self.manual_override}
    pub fn set_auto_profiles(&mut self,enabled:bool){self.auto_profiles=enabled;self.last_auto_match=None;}
    pub fn can_auto_select(&self)->bool{!self.hardware_busy&&!self.is_live()&&self.auto_profiles&&!self.manual_override&&self.profiles.get(self.selected_index)==Some(&self.draft)}
    pub fn profile_index_by_name(&self,name:&str)->Option<usize>{self.profiles.iter().position(|p|ordinal_eq(&p.name,name.trim()))}
    fn select_local(&mut self,index:usize)->Result<(),String>{
        let p=self.profiles.get(index).ok_or("Perfil inexistente.")?.clone();
        p.validate()?;if self.draft!=p||self.selected_index!=index{self.push_history(self.draft.clone());self.draft=p;self.selected_index=index;}Ok(())
    }
    pub fn save_profile(&mut self,name:&str)->Result<(),String>{self.save_profile_with_overwrite(name,false)}
    pub fn save_profile_with_overwrite(&mut self,name:&str,confirmed:bool)->Result<(),String>{
        let name=trimmed_name(name)?;
        let mut p=self.draft.clone();p.name=name;p.validate()?;
        let index=if let Some(i)=self.profile_index_by_name(&p.name){
            if i!=self.selected_index&&!confirmed {return Err("Já existe outro perfil com esse nome. Confirma a sua substituição.".into())}
            i
        }else{
            if self.profiles.len()>=MAX_PROFILES{return Err("Limite de perfis atingido.".into())}
            self.profiles.len()
        };
        // Record the base before any library mutation; no save discards a draft.
        let previous_name=self.profiles.get(index).map(|q|q.name.clone());
        if self.draft==p&&self.selected_index!=index{self.push_history(self.draft.clone());}else{self.replace_draft(p.clone())?;}
        if index==self.profiles.len(){self.profiles.push(p)}else{
            if let Some(old)=previous_name{self.rename_history_refs(&old,&p.name);}
            self.profiles[index]=p;
        }
        self.selected_index=index;self.last_auto_match=None;
        if self.auto_profiles{self.set_manual_override(true);}
        Ok(())
    }
    fn rename_history_refs(&mut self,old:&str,new:&str){
        for name in self.history_selected.iter_mut().flatten(){if ordinal_eq(name,old){*name=new.to_owned();}}
    }
    pub fn rename_profile(&mut self,index:usize,new_name:&str)->Result<(),String>{
        let new_name=trimmed_name(new_name)?;if index>=self.profiles.len(){return Err("Perfil inexistente.".into())}
        if self.profiles.iter().enumerate().any(|(i,p)|i!=index&&ordinal_eq(&p.name,&new_name)){return Err("Já existe um perfil com esse nome.".into())}
        let old=self.profiles[index].name.clone();
        // Renaming the library does not rename an unrelated imported draft.
        if index==self.selected_index&&ordinal_eq(&self.draft.name,&old){let mut d=self.draft.clone();d.name=new_name.clone();self.replace_draft(d)?;}
        self.rename_history_refs(&old,&new_name);
        self.profiles[index].name=new_name;self.last_auto_match=None;Ok(())
    }
    pub fn delete_profile(&mut self,index:usize)->Result<(),String>{
        if index>=self.profiles.len(){return Err("Perfil inexistente.".into())}
        if self.profiles.len()==1{return Err("Não podes eliminar o último perfil.".into())}
        if self.rules.iter().any(|r|r.profile_index==index){return Err("Remove as regras associadas antes de apagar este perfil.".into())}
        let removed_name=self.profiles[index].name.clone();
        if self.selected_index==index{
            let clean=self.draft==self.profiles[index];
            if clean{self.push_history(self.draft.clone());}
            self.profiles.remove(index);self.selected_index=index.min(self.profiles.len()-1);
            // Keep an unsaved draft intact after deleting its library base.
            if clean{self.draft=self.profiles[self.selected_index].clone();}
            if self.auto_profiles{self.set_manual_override(true);}
        }else{
            self.profiles.remove(index);if self.selected_index>index{self.selected_index-=1;}
        }
        for r in &mut self.rules{if r.profile_index>index{r.profile_index-=1;}}
        for name in &mut self.history_selected{
            if name.as_deref().is_some_and(|s|ordinal_eq(s,&removed_name)){*name=None;}
        }
        self.last_auto_match=None;Ok(())
    }
    pub fn reset_draft(&mut self){let mut p=Profile::default();
        if validate_name(&self.draft.name).is_ok(){p.name=self.draft.name.clone();}
        if self.replace_draft(p).is_ok()&&self.auto_profiles{self.set_manual_override(true);}
    }
    pub fn undo(&mut self)->Result<(),String>{
        self.draft=self.history.pop().ok_or("Não há alterações para desfazer.")?;
        let selected=self.history_selected.pop().flatten();
        if let Some(index)=selected.as_deref().and_then(|name|self.profile_index_by_name(name)){self.selected_index=index;}
        // Undo is deliberate; avoid automation immediately undoing it.
        self.last_auto_match=None;if self.auto_profiles{self.set_manual_override(true);}Ok(())
    }
    pub fn compare(&self)->String{
        let lang=self.language();
        let Some(old)=self.profiles.get(self.selected_index)else{return tr(lang,"Perfil não selecionado.").into()};
        let mut changes=Vec::new();
        if old.name!=self.draft.name{changes.push(tr(lang,"Nome"));}
        if old.lighting!=self.draft.lighting{changes.push(tr(lang,"Iluminação"));}
        if old.eq_presets!=self.draft.eq_presets{changes.push(tr(lang,"Equalização"));}
        if old.active_eq_slot!=self.draft.active_eq_slot{changes.push(tr(lang,"Perfil de EQ ativo"));}
        if old.mic!=self.draft.mic{changes.push(tr(lang,"Microfone"));}
        if changes.is_empty(){tr(lang,"Sem diferenças em relação ao perfil selecionado.").into()}else{localized_fmt(lang,"Alterações locais: {0}",&[&changes.join(", ")])}
    }
    pub fn compare_profiles(&self,a:usize,b:usize)->Result<String,String>{
        let left=self.profiles.get(a).ok_or("Primeiro perfil inexistente.")?;
        let right=self.profiles.get(b).ok_or("Segundo perfil inexistente.")?;
        left.validate()?;right.validate()?;Ok(profile_diff(self.language(),left,right))
    }
    /// Recent recoverable local drafts, never a hardware or application log.
    pub fn history_summary(&self)->String{
        let lang=self.language();
        if self.history.is_empty(){return tr(lang,"Sem alterações para desfazer.").into()}
        let mut lines=vec![tr(lang,"Rascunhos locais anteriores (mais recente primeiro):").to_owned()];
        for (i,p) in self.history.iter().enumerate().rev(){
            let after=self.history.get(i+1).unwrap_or(&self.draft);
            let changes=profile_diff(lang,p,after);
            let base=self.history_selected.get(i).and_then(|v|v.as_deref()).unwrap_or_else(||tr(lang,"rascunho sem perfil-base"));
            lines.push(localized_fmt(lang,"{0}. {1} (base: {2}): {3}",&[&(i+1).to_string(),&p.name,base,&changes.lines().take(3).collect::<Vec<_>>().join("; ")]));
        }
        lines.join("\n")
    }
    fn ensure_export_destination(&self,path:&Path)->Result<(),String>{
        if let Some(config)=&self.config_path{
            if same_destination(path,config)||same_destination(path,&lock_path(config)){
                return Err("Escolhe um destino diferente da configuração local e do ficheiro de bloqueio.".into());
            }
        }
        Ok(())
    }
    pub fn export_profile(&self,path:&Path)->Result<(),String>{self.ensure_export_destination(path)?;self.draft.validate()?;write_json(path,&self.draft)}
    pub fn import_profile(&mut self,path:&Path)->Result<(),String>{let p:Profile=read_json(path)?;self.replace_draft(p)?;if self.auto_profiles{self.set_manual_override(true);}Ok(())}
    /// Backup of the local library, draft, history and rules; not a dump of headset slots.
    pub fn backup(&self,path:&Path)->Result<(),String>{self.ensure_export_destination(path)?;let s=self.store();s.validate()?;write_json(path,&s)}
    pub fn restore(&mut self,path:&Path)->Result<(),String>{
        if self.hardware_busy{return Err("Aguarda ou cancela a operação real em curso.".into())}
        let s:Store=read_json(path)?;s.validate()?;let old=self.draft.clone();self.install_store(s);
        if old!=self.draft{self.push_history_entry(old,None);}
        if self.auto_profiles{self.set_manual_override(true);}Ok(())
    }
    pub fn add_rule(&mut self,exe:&str,profile_index:usize)->Result<(),String>{
        if exe.chars().any(|c|c.is_control()){return Err("Nome de executável inválido.".into())}
        let executable=exe.trim().to_owned();validate_executable(&executable)?;
        if profile_index>=self.profiles.len(){return Err("Perfil da regra inexistente.".into())}
        if let Some(r)=self.rules.iter_mut().find(|r|ordinal_eq(&r.executable,&executable)){r.profile_index=profile_index;self.last_auto_match=None;return Ok(())}
        if self.rules.len()>=MAX_RULES{return Err("Limite de regras atingido.".into())}
        self.rules.push(AppRule{executable,profile_index});self.last_auto_match=None;Ok(())
    }
    pub fn remove_rule(&mut self,index:usize)->Result<(),String>{
        if index>=self.rules.len(){return Err("Regra inexistente.".into())}self.rules.remove(index);self.last_auto_match=None;Ok(())
    }
    pub fn observe_foreground(&mut self,exe:&str)->Result<Option<String>,String>{
        // Never discard an unsaved draft on a focus change.
        if !self.can_auto_select(){self.last_auto_match=None;return Ok(None)}
        if validate_executable(exe).is_err(){return Ok(None)}
        let rule=self.rules.iter().find(|r|ordinal_eq(&r.executable,exe)).cloned();
        let Some(rule)=rule else{self.last_auto_match=None;return Ok(None)};
        if self.last_auto_match.as_deref()==Some(&rule.executable)&&self.selected_index==rule.profile_index{return Ok(None)}
        self.select_local(rule.profile_index)?;
        let msg=localized_fmt(self.language(),"Regra {0}: perfil local {1} (sem enviar aos auscultadores).",&[&rule.executable,&self.draft.name]);
        self.last_auto_match=Some(rule.executable);Ok(Some(msg))
    }
    pub fn persist(&self)->Result<(),String>{
        if let Some(notice)=self.storage_recovery_notice(){return Err(notice.to_owned())}
        if self._config_lock.is_none(){return Err("Armazenamento não configurado nesta sessão de teste.".into())}
        let Some(path)=&self.config_path else{return Err("Armazenamento não configurado nesta sessão de teste.".into())};
        let s=self.store();s.validate()?;write_json(path,&s)
    }
    pub fn diagnostics(&self)->String{
        let lang=self.language();
        let storage=if self.storage_recovery_notice().is_some(){"recuperação, original protegido"}else if self._config_lock.is_some(){"biblioteca local com bloqueio exclusivo"}else{"sessão de simulação"};
        let mode=if self.hardware_candidate(){
            if self.hardware_busy{"candidato hardware, operação em curso"}
            else if self.is_live(){"candidato hardware, interface aberta; última leitura"}
            else{"candidato hardware, sem ligação"}
        }else{"simulação, zero relatórios físicos"};
        let known=if self.status.battery_percent.is_some(){"sim"}else{"não"};
        let lines=[
            format!("Scape Local {}",env!("CARGO_PKG_VERSION")),
            localized_fmt(lang,"Modo: {0}",&[tr(lang,mode)]),
            localized_fmt(lang,"Armazenamento: {0}",&[tr(lang,storage)]),
            localized_fmt(lang,"Perfis: {0} | regras: {1} | histórico: {2}",&[&self.profiles.len().to_string(),&self.rules.len().to_string(),&self.history.len().to_string()]),
            localized_fmt(lang,"Operações simuladas: {0}",&[&self.simulated_applies.to_string()]),
            localized_fmt(lang,"Bateria conhecida: {0}",&[tr(lang,known)]),
            tr(lang,"Sem serial, endereço Bluetooth, caminhos, nomes de executáveis nem conteúdo de áudio.").to_owned(),
            tr(lang,"Backend físico não validado neste PC.").to_owned(),
        ];
        let mut report=lines.join("\n")+"\n";
        if let Some(first)=self.first_live_failure_text(){
            report.push_str("\n");report.push_str(tr(lang,"Primeira falha desta sessão:"));report.push('\n');
            report.push_str(&first);report.push('\n');
        }
        if self.hardware_poisoned(){
            report.push_str(tr(lang,"Sessão real bloqueada. Reinicia a aplicação e lê o estado; não repitas a alteração."));
            if let Some(reason)=LiveTransport::process_poison_reason(){
                report.push('\n');report.push_str(&localized_fmt(lang,"Motivo original P911: {0}",&[&reason]));
            }
            report.push('\n');
        }
        report
    }
    pub fn apply_simulated(&mut self)->Result<String,String>{
        self.draft.validate()?;
        // Build/verify only inert plans: no mock status pretending to be the physical headset.
        self.draft.lighting.preview(0.0)?;
        let lighting_supported=!self.draft.lighting.enabled||self.draft.lighting.effect.can_save();
        if lighting_supported{for payload in self.draft.lighting.encode_save()?{transport::validate_payload(&payload,0x0001,true)?;}}
        for (i,preset) in self.draft.eq_presets.iter().enumerate(){
            for payload in eq::encode_save(i as u8+1,preset)?{transport::validate_payload(&payload,0x0001,true)?;}
        }
        transport::validate_payload(&eq::encode_select_slot(self.draft.active_eq_slot)?,0x0001,false)?;
        self.simulated_applies=self.simulated_applies.saturating_add(1);
        let lang=self.language();
        let lighting=if lighting_supported{"RGB: plano validado."}else{"RGB: apenas pré-visualização deste efeito."};
        Ok(localized_fmt(lang,"Simulação concluída: EQ e definições locais validados. {0} Microfone: valores locais, estado físico desconhecido. Nenhum comando foi enviado.",&[tr(lang,lighting)]))
    }
    pub fn is_live(&self)->bool{self.hardware_candidate()&&self.live.is_some()}
    pub fn auto_apply_live_enabled(&self)->bool{false}
    pub fn set_auto_apply_live(&mut self,confirmed:bool)->Result<(),String>{
        if confirmed {return Err("A troca automática altera apenas o perfil local.".into())} Ok(())
    }
    pub fn disconnect_live(&mut self){self.live.take();self.live_pid=None;self.status=HeadsetStatus::default();self.last_status_read=None;}
    // Old broad/synchronous API paths are deliberately inert. Only the
    // confirmed, domain-specific worker below may own a physical session.
    pub fn connect_live(&mut self,_confirmed:bool)->Result<String,String>{Err("Usa o controlo explícito de ligação real.".into())}
    pub fn refresh_live(&mut self,_confirmed:bool)->Result<String,String>{Err("Usa o controlo explícito de consulta real.".into())}
    pub fn apply_live(&mut self,_confirmed:bool)->Result<String,String>{Err("Aplicação integral de perfil ao equipamento bloqueada.".into())}
    pub(crate) fn start_live_job(&mut self,command:LiveCommand,confirmed:bool)->Result<LiveJob,String>{
        if !self.hardware_candidate()||!confirmed{return Err("Comunicação real não autorizada nesta sessão.".into())}
        if self.storage_recovery_notice().is_some(){return Err("Comunicação real bloqueada durante a recuperação da configuração.".into())}
        if self.hardware_busy{return Err("Aguarda ou cancela a operação real em curso.".into())}
        if self.hardware_poisoned(){return Err("Sessão P911 incerta; reinicia a aplicação e verifica o dispositivo antes de voltar a ligar.".into())}
        match &command {
            LiveCommand::Connect if self.live.is_some()=>return Err("Desliga primeiro a interface real existente.".into()),
            LiveCommand::Connect=>{},
            _ if self.live.is_none()||self.live_pid.is_none()=>return Err("Liga primeiro o equipamento real.".into()),
            LiveCommand::Refresh=>{},
            LiveCommand::EqSelect{slot}|LiveCommand::EqTemporary{slot,..}|LiveCommand::EqSave{slot,..}
                if !matches!(*slot,2|3)=>return Err("EQ 1 Balanced é de fábrica; só as posições 2 e 3 podem ser selecionadas e editadas neste candidato.".into()),
            _ if self.status.connected!=Some(true)=>return Err("Auscultadores não confirmados como ligados.".into()),
            _=>{},
        }
        let cancel=self.live.as_ref().map(|l|l.cancellation_token()).unwrap_or_else(||Arc::new(AtomicBool::new(false)));
        if cancel.load(Ordering::Acquire){return Err("Sessão real cancelada; desliga a interface.".into())}
        let job=LiveJob{command,live:self.live.take(),pid:self.live_pid.take(),cancel,wrote:false,stage:"Pré-validação real",language:self.language()};
        self.hardware_busy=true;self.status=HeadsetStatus::default();self.last_status_read=None;
        Ok(job)
    }
    pub(crate) fn finish_live_job(&mut self,outcome:LiveOutcome)->Result<String,String>{
        if !self.hardware_busy||!self.hardware_candidate(){
            return Err("Resultado real de sessão já encerrada; não reutilizado.".into())
        }
        self.hardware_busy=false;
        if let Some(failure)=outcome.failure{
            if self.first_live_failure.is_none(){self.first_live_failure=Some(failure.clone());}
            self.latest_live_failure=Some(failure);
        }
        self.live=outcome.live;self.live_pid=outcome.pid;self.status=outcome.status;
        self.last_status_read=self.live.as_ref().map(|_|Instant::now());
        outcome.receipt
    }
    pub(crate) fn abandon_live_job(&mut self){
        self.hardware_busy=false;self.disconnect_live();
    }
}
fn profile_diff(lang:UiLanguage,a:&Profile,b:&Profile)->String{
    let mut out=Vec::new();
    macro_rules! field {($label:expr,$l:expr,$r:expr)=>{{let l=$l;let r=$r;if l!=r{out.push(format!("{}: {} → {}",$label,l,r));}}}}
    let yes=|v:bool| tr(lang,if v{"ligado"}else{"desligado"});
    let effect=|v:crate::rgb::Effect| tr(lang,match v{
        crate::rgb::Effect::Shift=>"Shift",crate::rgb::Effect::Still=>"Still",
        crate::rgb::Effect::Breathe=>"Breathe",crate::rgb::Effect::WaveRipple=>"WaveRipple",
        crate::rgb::Effect::TwoColorFade=>"TwoColorFade",crate::rgb::Effect::LavaLamp=>"LavaLamp",
    });
    let filter=|v:&eq::EqFilter| tr(lang,match v{
        eq::EqFilter::Peak=>"Peak",eq::EqFilter::LowShelf=>"LowShelf",eq::EqFilter::HighShelf=>"HighShelf",
    });
    field!(tr(lang,"Nome"),&a.name,&b.name);
    field!(tr(lang,"EQ ativo"),a.active_eq_slot,b.active_eq_slot);
    if a.lighting.enabled!=b.lighting.enabled{out.push(format!("{}: {} → {}",tr(lang,"RGB"),yes(a.lighting.enabled),yes(b.lighting.enabled)));}
    if a.lighting.effect!=b.lighting.effect{out.push(format!("{}: {} → {}",tr(lang,"Efeito RGB"),effect(a.lighting.effect),effect(b.lighting.effect)));}
    field!(tr(lang,"Brilho RGB (%)"),a.lighting.brightness,b.lighting.brightness);
    field!(tr(lang,"Velocidade RGB"),a.lighting.speed,b.lighting.speed);
    let palette=|l:&LightingSettings|l.colors.iter().map(|c|c.to_hex()).collect::<Vec<_>>().join(", ");
    field!(tr(lang,"Paleta RGB"),palette(&a.lighting),palette(&b.lighting));
    let wave=|l:&LightingSettings| format!("{}/{}/{}/{}",l.wave.up,l.wave.top,l.wave.down,l.wave.frequency);
    field!(tr(lang,"Onda (subida/topo/descida/frequência)"),wave(&a.lighting),wave(&b.lighting));
    for (i,(l,r)) in a.eq_presets.iter().zip(&b.eq_presets).enumerate(){
        let slot=(i+1).to_string();
        field!(localized_fmt(lang,"EQ {0} · nome",&[&slot]),&l.name,&r.name);
        let band=|v:Option<&eq::EqBand>|v.map_or_else(||tr(lang,"ausente").into(),|x|format!("{}, {} Hz, {} dB, Q {}",filter(&x.filter),x.freq_hz,x.gain_db,x.q));
        for n in 0..l.bands.len().max(r.bands.len()){
            if l.bands.get(n)!=r.bands.get(n){out.push(localized_fmt(lang,"EQ {0} · banda {1}: {2} → {3}",&[&slot,&(n+1).to_string(),&band(l.bands.get(n)),&band(r.bands.get(n))]));}
        }
    }
    field!(tr(lang,"Retorno de voz"),yes(a.mic.sidetone_enabled),yes(b.mic.sidetone_enabled));
    field!(tr(lang,"Nível de retorno (%)"),a.mic.sidetone_percent,b.mic.sidetone_percent);
    field!(tr(lang,"Cancelamento de ruído"),yes(a.mic.noise_cancellation),yes(b.mic.noise_cancellation));
    if out.is_empty(){tr(lang,"Sem diferenças.").into()}else{out.join("\n")}
}
// Same one-character ordinal case matching as the foreground observer.
// Do not use expanding Unicode folds for executable basenames.
fn ordinal_eq(a:&str,b:&str)->bool{
    if a.eq_ignore_ascii_case(b){return true}
    let mut aa=a.chars();let mut bb=b.chars();
    loop{ match (aa.next(),bb.next()){
        (None,None)=>return true,
        (Some(x),Some(y)) if x==y=>{},
        (Some(x),Some(y))=>{let mut x=x.to_uppercase();let mut y=y.to_uppercase();if x.next()!=y.next()||x.next().is_some()||y.next().is_some(){return false}},
        _=>return false,
    }}
}
fn validate_name(s:&str)->Result<(),String>{
    if s.trim()!=s||s.is_empty()||s.chars().count()>80||s.chars().any(|c|c.is_control()){Err("Nome inválido (1 a 80 caracteres, sem espaços nas extremidades nem caracteres de controlo).".into())}else{Ok(())}
}
fn trimmed_name(s:&str)->Result<String,String>{
    if s.chars().any(|c|c.is_control()){return Err("Nome inválido.".into())}
    let s=s.trim();validate_name(s)?;Ok(s.to_owned())
}
fn validate_executable(s:&str)->Result<(),String>{
    if s.trim()!=s||s.encode_utf16().count()>255||s.len()<5||!s.get(s.len()-4..).is_some_and(|x|x.eq_ignore_ascii_case(".exe"))||s.contains(['\\','/',':','*','?','<','>','|','"'])||s.chars().any(|c|c.is_control()){
        Err("Usa apenas o nome exato de um executável, por exemplo jogo.exe.".into())
    }else{Ok(())}
}
fn regular_file(m:&fs::Metadata)->bool{
    use std::os::windows::fs::MetadataExt;
    // Exclude symbolic links and other reparse points (file attribute 0x0400).
    m.is_file()&&m.file_attributes()&0x0400==0
}
fn lock_path(config:&Path)->PathBuf{config.with_extension("lock")}
fn lock_store(config:&Path)->Result<fs::File,String>{
    use std::os::windows::fs::OpenOptionsExt;
    let path=lock_path(config);
    let include_error=|e:std::io::Error|format!("Não foi possível bloquear a configuração local (pode estar aberta noutra instância): {e}");
    match fs::symlink_metadata(&path){
        Ok(m) if !regular_file(&m)||m.len()!=0=>return Err("O ficheiro de bloqueio existente não é válido; não foi alterado.".into()),
        Ok(_)=>{},
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},
        Err(e)=>return Err(include_error(e)),
    }
    // A zero-byte lock sentinel persists; exclusive Windows sharing is released
    // by the OS even on crash. Never delete or truncate any competing lock.
    let f=fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).share_mode(0).open(path).map_err(include_error)?;
    let m=f.metadata().map_err(include_error)?;
    if !regular_file(&m)||m.len()!=0{return Err("O ficheiro de bloqueio não é válido.".into())}
    Ok(f)
}
fn same_destination(a:&Path,b:&Path)->bool{
    fn absolute(p:&Path)->Option<PathBuf>{
        if let Ok(p)=fs::canonicalize(p){return Some(p)}
        let parent=p.parent().filter(|x|!x.as_os_str().is_empty()).unwrap_or_else(||Path::new("."));
        Some(fs::canonicalize(parent).ok()?.join(p.file_name()?))
    }
    match (absolute(a),absolute(b)){(Some(a),Some(b))=>ordinal_eq(&a.to_string_lossy(),&b.to_string_lossy()),_=>a==b}
}
fn read_json<T:serde::de::DeserializeOwned>(p:&Path)->Result<T,String>{
    let m=fs::symlink_metadata(p).map_err(|e|format!("Não foi possível verificar o ficheiro: {e}"))?;
    if !regular_file(&m){return Err("Seleciona um ficheiro normal, não uma ligação ou diretório.".into())}
    if m.len()>MAX_FILE{return Err("Ficheiro de configuração demasiado grande.".into())}
    let f=fs::File::open(p).map_err(|e|format!("Não foi possível abrir o ficheiro: {e}"))?;
    if !regular_file(&f.metadata().map_err(|e|e.to_string())?){return Err("Ficheiro inválido.".into())}
    let mut text=Vec::new();f.take(MAX_FILE+1).read_to_end(&mut text).map_err(|e|e.to_string())?;
    if text.len() as u64>MAX_FILE{return Err("Ficheiro de configuração demasiado grande.".into())}
    serde_json::from_slice(&text).map_err(|e|format!("Formato inválido: {e}"))
}
fn write_json<T:Serialize>(path:&Path,value:&T)->Result<(),String>{
    match fs::symlink_metadata(path){
        Ok(m) if !regular_file(&m)=>return Err("O destino não é um ficheiro normal.".into()),
        Ok(_)=>{},Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{},Err(e)=>return Err(e.to_string()),
    }
    let data=serde_json::to_vec_pretty(value).map_err(|e|e.to_string())?;
    if data.len() as u64>MAX_FILE{return Err("Configuração demasiado grande.".into())}
    let fname=path.file_name().ok_or("Destino inválido.")?.to_string_lossy();
    let tmp=path.with_file_name(format!(".{fname}.{}.{}.tmp",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e|e.to_string())?.as_nanos()));
    let mut file=fs::OpenOptions::new().write(true).create_new(true).open(&tmp).map_err(|e|e.to_string())?;
    let result=(||{file.write_all(&data)?;file.sync_all()?;drop(file);fs::rename(&tmp,path)})();
    if let Err(e)=result{let _=fs::remove_file(&tmp);return Err(e.to_string())}Ok(())
}
#[inline]
fn guard_physical_boundary(){
    #[cfg(test)] panic!("A test attempted to touch the physical HID boundary");
}
trait ReportLink {
    fn transact(&mut self, data:&[u8], reply:bool)->Result<Option<Vec<u8>>,String>;
    // Only fake links use the default. The physical implementation has a
    // separate lower-level mutation gate and independent readback state.
    fn mutate(&mut self,data:&[u8])->Result<Option<Vec<u8>>,String>{self.transact(data,true)}
    fn select_eq(&mut self,data:&[u8])->Result<(),String>{self.transact(data,false).map(|_|())}
    fn prepare_eq_save(&mut self,slot:u8,preset:&EqPreset)->Result<Vec<Vec<u8>>,String>{eq::encode_save(slot,preset)}
    // The test double builds an inert checked plan. Real transport must arm
    // a domain-scoped, canonical sequence after its own state/ownership gate.
    fn prepare_rgb_save(&mut self,desired:&LightingSettings)->Result<Vec<Vec<u8>>,String>{
        desired.encode_device_save()
    }
}
impl ReportLink for LiveTransport {
    fn transact(&mut self,data:&[u8],reply:bool)->Result<Option<Vec<u8>>,String>{
        guard_physical_boundary();
        LiveTransport::transact(self,data,reply)
    }
    fn mutate(&mut self,data:&[u8])->Result<Option<Vec<u8>>,String>{
        guard_physical_boundary();
        LiveTransport::transact_mutation(self,data,true,true)
    }
    fn select_eq(&mut self,data:&[u8])->Result<(),String>{
        guard_physical_boundary();
        LiveTransport::transact_mutation(self,data,false,true).map(|_|())
    }
    fn prepare_eq_save(&mut self,slot:u8,preset:&EqPreset)->Result<Vec<Vec<u8>>,String>{
        guard_physical_boundary();
        LiveTransport::prepare_eq_save(self,slot,preset,true)
    }
    fn prepare_rgb_save(&mut self,desired:&LightingSettings)->Result<Vec<Vec<u8>>,String>{
        guard_physical_boundary();
        LiveTransport::prepare_rgb_save(self,desired,true)
    }
}
fn query_status(live:&mut impl ReportLink,pid:u16)->Result<HeadsetStatus,String>{
    if pid==0x0001{
        let reply=live.transact(&[0x11,0x21],true)?.ok_or("Sem resposta do dongle.")?;
        let dongle=mic::parse_status(&reply)?;
        if dongle.connected!=Some(true)&&dongle.wireless_connected!=Some(true){return Ok(dongle)}
    }
    let reply=live.transact(&[0xF1,0x21],true)?.ok_or("Sem resposta de estado dos auscultadores.")?;
    mic::parse_status(&reply)
}
fn select_and_confirm(live:&mut impl ReportLink,slot:u8,cancel:&AtomicBool)->Result<HeadsetStatus,String>{
    if !matches!(slot,2|3){return Err("EQ 1 Balanced é de fábrica; só as posições 2 e 3 podem ser selecionadas e editadas neste candidato.".into())}
    check_cancel(cancel)?;
    let select=eq::encode_select_slot(slot)?;
    live.select_eq(&select)?;
    // The transport permits only an immediate F1/21 while selection is unverified.
    // Do not call query_status() here: over radio it starts by polling the dongle.
    check_cancel(cancel)?;
    let reply=live.transact(&mic::HEADSET_STATUS_REQUEST,true)?.ok_or("Sem confirmação da seleção EQ.")?;
    let status=mic::parse_status(&reply)?;
    if status.connected!=Some(true)||status.active_eq_slot!=Some(slot){return Err("Seleção EQ incerta; operação interrompida.".into())}
    Ok(status)
}
fn verify_eq_read(slot:u8,preset:&EqPreset,reply:&[u8])->Result<(),String>{
    let read=eq::parse_settings(reply,slot)?;
    // An unassigned slot and the deliberate 22 kHz flat marker both decode to no bands.
    // An assigned slot has the slot ID, all three sample rates, and a first enabled point.
    if reply.get(2)!=Some(&((slot<<4)|7))||read.first_point_disabled
        ||read.band_indices.iter().copied().ne(0..preset.bands.len() as u8)
        ||read.bands.len()!=preset.bands.len()
        ||read.bands.iter().zip(&preset.bands).any(|(a,b)|a.filter!=b.filter||a.freq_hz!=b.freq_hz||(a.gain_db-b.gain_db).abs()>1e-4||(a.q-b.q).abs()>1e-4)
    {return Err(format!("O conteúdo lido da posição EQ {slot} não confirma o rascunho."))}
    Ok(())
}
// false means still at the previous value: bounded read-only polling, never repeat a write.
// Any divergent/unknown value or unsolicited mic change aborts the sequence.
fn verify_mic_step(before:&HeadsetStatus, after:&HeadsetStatus, op:&[u8])->Result<bool,String>{
    if before.connected!=Some(true)||after.connected!=Some(true){return Err("Ligação incerta durante a confirmação do microfone.".into())}
    let old=(before.sidetone_enabled,before.sidetone_raw,before.sidetone_percent,before.noise_cancellation);
    let new=(after.sidetone_enabled,after.sidetone_raw,after.sidetone_percent,after.noise_cancellation);
    if old==new{return Ok(false)}
    let mut expected=old;
    match op {
        [0xF1,0x34,0,0]=>expected.0=Some(false),
        [0xF1,0x34,1,1]=>expected.0=Some(true),
        [0xF1,0x36,v @ 0..=1]=>expected.3=Some(*v!=0),
        [0xF1,0x34,dir @ (2|3),amount @ 1..=50]=>{
            let raw=old.1.ok_or("Nível inicial desconhecido.")?;
            let next=if *dir==2{raw.checked_add(*amount)}else{raw.checked_sub(*amount)}.ok_or("Passo relativo inválido.")?;
            // Raw 50 may normalise to 0 only on descent, not when bootstrapping upward.
            let observed=if *dir==3 && next==50 && new.1==Some(0){0}else{next};
            expected.1=Some(observed);
            expected.2=Some(mic::sidetone_percent(observed).ok_or("Passo de retorno de voz não documentado.")?);
        }
        _=>return Err("Comando de microfone sem verificação conhecida.".into()),
    }
    if new!=expected{return Err("Alteração do microfone inesperada: operação interrompida, sem repetir o comando.".into())}
    Ok(true)
}
/// One immutable, deliberately confirmed UI operation. RGB and editable EQ
/// slots may save explicitly; never apply a whole library profile.
#[derive(Clone,Debug)]
pub(crate) enum LiveCommand {
    Connect, Refresh,
    RgbEnabled(bool),
    RgbSave(LightingSettings),
    EqSelect{slot:u8},
    EqTemporary{slot:u8,preset:EqPreset},
    EqSave{slot:u8,preset:EqPreset},
    EqInspect{draft_slot:u8,preset:EqPreset},
    SidetoneStep{enabled:bool,percent:u8},
    NoiseCancellation(bool),
}
#[derive(Clone,Debug)]
struct LiveFailure{
    operation:&'static str,slot:Option<u8>,mode:Option<u8>,
    stage:&'static str,reason:String,mutation_attempted:bool,
}
impl LiveFailure{
    fn describe(&self,lang:UiLanguage)->String{
        let op=tr(lang,self.operation);
        let operation=match (self.slot,self.mode){
            (Some(slot),Some(mode))=>localized_fmt(lang,"{0} · EQ {1} · modo {2}",&[op,&slot.to_string(),&mode.to_string()]),
            (Some(slot),None)=>localized_fmt(lang,"{0} · EQ {1}",&[op,&slot.to_string()]),
            _=>op.to_owned(),
        };
        let attempt=tr(lang,if self.mutation_attempted{"Pode ter sido enviada uma alteração."}else{"Nenhuma escrita física iniciada nesta operação."});
        let reason=localized_notice(lang,&self.reason);
        localized_fmt(lang,"Falha real: {0}\r\nEtapa: {1}\r\n{2}\r\nMotivo: {3}",&[&operation,tr(lang,self.stage),attempt,&reason])
    }
}
impl LiveCommand{
    fn failure_context(&self)->(&'static str,Option<u8>,Option<u8>){
        match self{
            Self::Connect=>("Ligação real",None,None),
            Self::Refresh=>("Consulta real",None,None),
            Self::RgbEnabled(_)=>("Seleção RGB",None,None),
            Self::RgbSave(_)=>("Gravação RGB",None,None),
            Self::EqSelect{slot}=>("Seleção EQ",Some(*slot),None),
            Self::EqTemporary{slot,..}=>("Prévia EQ",Some(*slot),Some(1)),
            Self::EqSave{slot,..}=>("Gravação EQ",Some(*slot),Some(2)),
            Self::EqInspect{..}=>("Leitura do EQ físico",None,None),
            Self::SidetoneStep{..}=>("Retorno de voz",None,None),
            Self::NoiseCancellation(..)=>("Cancelamento de ruído",None,None),
        }
    }
}
pub(crate) struct LiveJob {
    command:LiveCommand,
    live:Option<LiveTransport>,
    pid:Option<u16>,
    cancel:Arc<AtomicBool>,
    wrote:bool,
    stage:&'static str,language:UiLanguage,
}
pub(crate) struct LiveOutcome {
    live:Option<LiveTransport>,
    pid:Option<u16>,
    status:HeadsetStatus,
    receipt:Result<String,String>,
    failure:Option<LiveFailure>,
}
impl LiveJob {
    pub(crate) fn cancellation_token(&self)->Arc<AtomicBool>{self.cancel.clone()}
    /// Run only on a worker; no GUI callback, draft read or configuration write.
    pub(crate) fn execute(mut self)->LiveOutcome{
        let before=self.live.as_ref().map_or(0,LiveTransport::mutation_counter);
        let mut result=self.execute_inner();
        // Preserve the original failure if cancellation raced with it.
        if self.cancel.load(Ordering::Acquire)&&result.is_ok(){
            result=Err("Operação real cancelada; resultado por verificar.".into());
        }
        let attempted=self.live.as_ref().is_some_and(|link|link.mutation_counter()!=before);
        match result {
            Ok((status,msg))=>LiveOutcome{live:self.live.take(),pid:self.pid,status,receipt:Ok(msg),failure:None},
            Err(e)=>{
                let (operation,slot,mode)=self.command.failure_context();
                // Only an actual physical mutation attempt can make an
                // app-side semantic failure uncertain; the transport still
                // poisons every I/O/ambiguity failure independently.
                if attempted{if let Some(link)=self.live.as_mut(){
                    link.poison_session_with_reason(&format!("{}: {e}",self.stage));
                }}
                let failure=LiveFailure{operation,slot,mode,stage:self.stage,reason:e.clone(),mutation_attempted:attempted};
                self.live.take();
                LiveOutcome{live:None,pid:None,status:HeadsetStatus::default(),
                    receipt:Err(format!("Sessão real encerrada; nenhuma alteração será repetida automaticamente. {e}")),failure:Some(failure)}
            }
        }
    }
    fn execute_inner(&mut self)->Result<(HeadsetStatus,String),String>{
        check_cancel(&self.cancel)?;
        if matches!(&self.command,LiveCommand::Connect){
            self.stage="Ligação exclusiva P911";
            guard_physical_boundary();
            let candidates=transport::live_candidates()?;
            if candidates.len()!=1{return Err(format!("Foram encontrados {} dispositivos compatíveis; ligação recusada por ambiguidade ou ausência.",candidates.len()))}
            check_cancel(&self.cancel)?;
            let candidate=&candidates[0];
            let permit=LivePermit::explicit_confirmation(true)?;
            self.live=Some(LiveTransport::open_with_cancellation(candidate,permit,self.cancel.clone())?);
            self.pid=Some(candidate.pid);
        }
        let pid=self.pid.ok_or("Sem ligação real.")?;
        let link=self.live.as_mut().ok_or("Sem ligação real.")?;
        let cancel=&*self.cancel;
        let wrote=&mut self.wrote;
        let stage=&mut self.stage;
        *stage="Operação real";
        match &self.command {
            LiveCommand::Connect|LiveCommand::Refresh=>{
                *stage="F1/21 · estado";
                check_cancel(cancel)?;
                let status=query_status(link,pid)?;
                let message=if status.connected==Some(true){
                    "Interface P911 verificada; estado lido, sem alterar definições."
                }else{"Interface aberta; ligação aos auscultadores por confirmar."};
                Ok((status,message.into()))
            }
            LiveCommand::RgbEnabled(enabled)=>{*stage="Seleção RGB";live_rgb(link,pid,*enabled,cancel,wrote)},
            LiveCommand::RgbSave(desired)=>{*stage="Gravação RGB";live_rgb_save(link,pid,desired,cancel,wrote)},
            LiveCommand::EqSelect{slot}=>live_eq_select_traced(link,pid,*slot,cancel,wrote,stage),
            LiveCommand::EqTemporary{slot,preset}=>live_eq_edit(link,pid,*slot,preset,false,cancel,wrote,stage),
            LiveCommand::EqSave{slot,preset}=>live_eq_edit(link,pid,*slot,preset,true,cancel,wrote,stage),
            LiveCommand::EqInspect{draft_slot,preset}=>live_eq_inspect(link,pid,*draft_slot,preset,cancel,stage,self.language),
            LiveCommand::SidetoneStep{enabled,percent}=>{*stage="Retorno de voz";live_sidetone(link,pid,*enabled,*percent,cancel,wrote)},
            LiveCommand::NoiseCancellation(enabled)=>{*stage="Cancelamento de ruído";live_enc(link,pid,*enabled,cancel,wrote)},
        }
    }
}
fn check_cancel(cancel:&AtomicBool)->Result<(),String>{
    if cancel.load(Ordering::Acquire){Err("Operação real cancelada; resultado por verificar.".into())}else{Ok(())}
}
fn connected_status(link:&mut impl ReportLink,pid:u16,cancel:&AtomicBool)->Result<HeadsetStatus,String>{
    check_cancel(cancel)?;
    let status=query_status(link,pid)?;
    if status.connected!=Some(true){return Err("Auscultadores não confirmados como ligados.".into())}
    check_cancel(cancel)?;
    Ok(status)
}
fn write_domain_step(link:&mut impl ReportLink,pid:u16,payload:&[u8],cancel:&AtomicBool,wrote:&mut bool)->Result<(),String>{
    check_cancel(cancel)?;
    transport::validate_payload(payload,pid,true)?;
    // Mark before dispatch: an error/timeout can occur after a partial effect.
    *wrote=true;
    link.mutate(payload)?.ok_or("Sem resposta à alteração real.")?;
    Ok(())
}
const READBACK_POLLS:usize=3;
fn wait_verified_status(link:&mut impl ReportLink,pid:u16,cancel:&AtomicBool,
    mut verify:impl FnMut(&HeadsetStatus)->Result<bool,String>)->Result<HeadsetStatus,String>{
    for i in 0..READBACK_POLLS{
        check_cancel(cancel)?;
        if i!=0{std::thread::sleep(Duration::from_millis(120));}
        let status=connected_status(link,pid,cancel)?;
        if verify(&status)?{return Ok(status)}
    }
    Err("Alteração real sem confirmação por leitura; não repetida.".into())
}
fn live_rgb(link:&mut impl ReportLink,pid:u16,enabled:bool,cancel:&AtomicBool,wrote:&mut bool)->Result<(HeadsetStatus,String),String>{
    let before=connected_status(link,pid,cancel)?;
    let old=before.lights_enabled.ok_or("Estado do RGB desconhecido.")?;
    if old==enabled{return Ok((before,"Seleção do RGB já correspondia ao estado lido; sem alteração.".into()))}
    let packet=LightingSettings::encode_toggle(enabled);
    write_domain_step(link,pid,&packet,cancel,wrote)?;
    let status=wait_verified_status(link,pid,cancel,|s|{
        match s.lights_enabled{
            Some(v) if v==enabled=>Ok(true),
            Some(v) if v==old=>Ok(false),
            _=>Err("Estado do RGB incerto após alteração.".into()),
        }
    })?;
    Ok((status,"Seleção do efeito RGB existente confirmada por leitura; emissão física de luz não verificada.".into()))
}
/// Authorize precisely one replacement of the stored RGB effect (slot 1).
/// The prior header must be readable, but it is NOT a full device backup.
/// The transport independently gates Windows Dynamic Lighting ownership,
/// canonical packets, ACKs and post-commit header/selection verification.
fn live_rgb_save(link:&mut impl ReportLink,pid:u16,desired:&LightingSettings,cancel:&AtomicBool,wrote:&mut bool)->Result<(HeadsetStatus,String),String>{
    desired.validate()?;
    if !desired.enabled{return Err("Para desligar o RGB, usa o controlo Ligar/desligar RGB; não é necessário substituir o efeito guardado.".into())}
    if !desired.effect.can_save(){return Err("Efeito RGB não suportado para gravação.".into())}
    let before=connected_status(link,pid,cancel)?;
    before.lights_enabled.ok_or("Estado do RGB desconhecido.")?;
    let query=rgb::encode_get_metadata();
    check_cancel(cancel)?;
    let previous=link.transact(&query,true)?.ok_or("Sem leitura dos metadados RGB existentes.")?;
    rgb::parse_metadata(&previous)?;
    // Fresh F1 after the preflight metadata read. prepare_rgb_save performs
    // no I/O, and separately checks WDL ownership and confirmation.
    let fresh=connected_status(link,pid,cancel)?;
    fresh.lights_enabled.ok_or("Estado do RGB desconhecido.")?;
    check_cancel(cancel)?;
    let plan=link.prepare_rgb_save(desired)?;
    if plan.len()<4||plan.first().and_then(|p|p.get(1))!=Some(&0x01)
        ||plan.get(plan.len()-2).map(Vec::as_slice)!=Some(&[0xa4,0x03][..])
        ||plan.last().map(Vec::as_slice)!=Some(&[0xa4,0x04,1][..])
        ||plan[1..plan.len()-2].iter().any(|p|p.get(1)!=Some(&0x02))
    {return Err("Plano de gravação RGB inválido.".into())}
    for packet in &plan{transport::validate_payload(packet,pid,true)?;}
    for packet in &plan{write_domain_step(link,pid,packet,cancel,wrote)?;}
    // No offset other than zero is proven by the official metadata reader.
    // The header check therefore must not be presented as frame verification.
    check_cancel(cancel)?;
    let reply=link.transact(&query,true)?.ok_or("Sem leitura de confirmação RGB.")?;
    let observed=rgb::parse_metadata(&reply)?;
    if !observed.matches_device_settings(desired){return Err("Metadados RGB lidos não correspondem à iluminação enviada; não repetir.".into())}
    let status=wait_verified_status(link,pid,cancel,|s|match s.lights_enabled{
        Some(true)=>Ok(true),
        Some(false)=>Ok(false), // bounded reads only; never retry the upload/select
        None=>Err("Seleção do efeito RGB guardado não confirmada; não repetir.".into()),
    })?;
    Ok((status,"Iluminação gravada: cabeçalho/metadados e seleção do efeito confirmados por leitura. Fotogramas e emissão física de luz não verificados.".into()))
}

#[cfg(test)]
fn live_eq_select(link:&mut impl ReportLink,pid:u16,slot:u8,cancel:&AtomicBool,wrote:&mut bool)->Result<(HeadsetStatus,String),String>{
    live_eq_select_traced(link,pid,slot,cancel,wrote,&mut "Pré-validação EQ")
}
fn live_eq_select_traced(link:&mut impl ReportLink,pid:u16,slot:u8,cancel:&AtomicBool,wrote:&mut bool,stage:&mut &'static str)->Result<(HeadsetStatus,String),String>{
    *stage="Pré-validação EQ";
    if !matches!(slot,2|3){return Err("EQ 1 Balanced é de fábrica; só as posições 2 e 3 podem ser selecionadas e editadas neste candidato.".into())}
    *stage="F1/21 · estado";
    let before=connected_status(link,pid,cancel)?;
    let active=before.active_eq_slot.ok_or("Posição EQ ativa desconhecida.")?;
    if active==slot{return Ok((before,"A posição EQ solicitada já está ativa; nenhuma alteração enviada.".into()))}
    check_cancel(cancel)?;
    // An uncertain selection is also a physical mutation: no repeat.
    *wrote=true;
    *stage="A7/07 → F1/21 · seleção";
    let status=select_and_confirm(link,slot,cancel)?;
    Ok((status,"Seleção EQ física confirmada por leitura. Nenhum parâmetro nem coeficiente foi alterado.".into()))
}

fn read_eq_baseline(link:&mut impl ReportLink,slot:u8,cancel:&AtomicBool)->Result<(),String>{
    check_cancel(cancel)?;
    let get=eq::encode_get_settings(slot)?;
    let reply=link.transact(&get,true)?.ok_or("Sem leitura de confirmação EQ.")?;
    let old=eq::parse_settings(&reply,slot)?;
    if reply.get(2)==Some(&((slot<<4)|7))&&!old.first_point_disabled{return Ok(())}
    // Official 2/3 may initially be unassigned and use factory copies 4/5.
    // Read the matching factory copy only; never edit a factory slot, never
    // accept ambiguous sparse data as an unassigned slot.
    if !old.first_point_disabled||!old.bands.is_empty()||
        (reply.get(2)!=Some(&0)&&reply.get(2)!=Some(&((slot<<4)|7))){
        return Err("A posição EQ ativa não tem uma configuração de referência verificável.".into())
    }
    let factory=slot+2;
    check_cancel(cancel)?;
    let query=eq::encode_get_settings(factory)?;
    let reply=link.transact(&query,true)?.ok_or("Sem leitura da referência EQ de fábrica.")?;
    let reference=eq::parse_settings(&reply,factory)?;
    if reply.get(2)!=Some(&((factory<<4)|7))||reference.first_point_disabled{
        return Err("A referência EQ de fábrica não foi confirmada.".into())
    }
    Ok(())
}

#[cfg(test)]
fn live_eq_preview(link:&mut impl ReportLink,pid:u16,slot:u8,preset:&EqPreset,cancel:&AtomicBool,wrote:&mut bool)->Result<(HeadsetStatus,String),String>{
    live_eq_edit(link,pid,slot,preset,false,cancel,wrote,&mut "Pré-validação EQ")
}
#[cfg(test)]
fn live_eq_save(link:&mut impl ReportLink,pid:u16,slot:u8,preset:&EqPreset,cancel:&AtomicBool,wrote:&mut bool)->Result<(HeadsetStatus,String),String>{
    live_eq_edit(link,pid,slot,preset,true,cancel,wrote,&mut "Pré-validação EQ")
}
fn live_eq_edit(link:&mut impl ReportLink,pid:u16,slot:u8,preset:&EqPreset,persist:bool,cancel:&AtomicBool,wrote:&mut bool,stage:&mut &'static str)->Result<(HeadsetStatus,String),String>{
    *stage="Pré-validação EQ";
    if !matches!(slot,2|3){return Err("EQ 1 Balanced é de fábrica; só as posições 2 e 3 podem ser selecionadas e editadas neste candidato.".into())}
    let expected=if persist{eq::encode_save(slot,preset)?}else{eq::encode_live(slot,preset)?};
    for packet in &expected{transport::validate_payload(packet,pid,true)?;}
    *stage="F1/21 · estado";
    let before=connected_status(link,pid,cancel)?;
    if before.active_eq_slot!=Some(slot){return Err("Só é permitida a posição EQ já ativa e confirmada no equipamento.".into())}
    *stage="A7/04 · referência EQ";
    read_eq_baseline(link,slot,cancel)?;
    let get=eq::encode_get_settings(slot)?;
    // A separate physical slot selection must have been confirmed. A fresh
    // state check immediately before any write ensures the active slot has
    // not changed. Persistent mode 2 has a separate transport authorization.
    *stage="F1/21 · estado";
    let fresh=connected_status(link,pid,cancel)?;
    if fresh.active_eq_slot!=Some(slot){return Err("A posição EQ mudou antes da alteração.".into())}
    check_cancel(cancel)?;
    *stage="Preparação do plano EQ";
    let plan=if persist{link.prepare_eq_save(slot,preset)?}else{expected.clone()};
    if plan!=expected{return Err("Plano de gravação EQ não canónico.".into())}
    for packet in &plan{
        *stage=match packet.get(1).copied(){Some(0x01)=>"A7/01 · parâmetros",Some(0x02)=>"A7/02 · coeficientes",Some(0x03)=>"A7/03 · commit",_=>"Pré-validação EQ"};
        write_domain_step(link,pid,packet,cancel,wrote)?;
    }
    *stage="A7/04 · leitura EQ";
    check_cancel(cancel)?;
    let reply=link.transact(&get,true)?.ok_or("Sem leitura de confirmação EQ.")?;
    verify_eq_read(slot,preset,&reply)?;
    for packet in &plan{
        if packet.get(1)!=Some(&0x02){continue}
        *stage="A7/05 · leitura de coeficientes";
        check_cancel(cancel)?;
        if packet.len()!=25{return Err("Plano de coeficientes EQ inválido.".into())}
        let rate=packet[3];let index=packet[4];
        let query=eq::encode_get_coeff(slot,rate,index)?;
        let reply=link.transact(&query,true)?.ok_or("Sem leitura de confirmação dos coeficientes EQ.")?;
        let actual=eq::parse_coeff(&reply,slot,rate,index)?;
        if actual.iter().zip(packet[5..].chunks_exact(4)).any(|(x,b)|x.to_bits()!=u32::from_le_bytes([b[0],b[1],b[2],b[3]])){
            return Err("Coeficientes EQ lidos não correspondem ao plano enviado.".into())
        }
    }
    if persist{
        *stage="A7/04 · leitura de identificador";
        check_cancel(cancel)?;
        let query=eq::encode_get_metadata(slot)?;
        let reply=link.transact(&query,true)?.ok_or("Sem leitura de confirmação dos metadados EQ.")?;
        if eq::parse_metadata(&reply,slot)?!=preset.preset_uid()?{
            return Err("Identificador EQ guardado não corresponde ao enviado.".into())
        }
    }
    *stage="F1/21 · confirmação final";
    let status=connected_status(link,pid,cancel)?;
    if status.active_eq_slot!=Some(slot){return Err("A posição EQ mudou durante a confirmação.".into())}
    let receipt=if persist{"EQ modo 2 guardado: posição ativa, parâmetros, coeficientes e identificador confirmados por leitura. Efeito auditivo e retenção após reinício não verificados."}
        else{"Prévia EQ modo 1: posição ativa, parâmetros e coeficientes confirmados por leitura; sem comando de gravação permanente nem verificação auditiva."};
    Ok((status,receipt.into()))
}
/// Explicit, read-only inspection after reconnection. Observe the actual
/// active EQ and compare it with the immutable local draft; never select a
/// different slot, send a commit, or copy physical values into the library.
fn live_eq_inspect(link:&mut impl ReportLink,pid:u16,draft_slot:u8,expected:&EqPreset,cancel:&AtomicBool,stage:&mut &'static str,lang:UiLanguage)->Result<(HeadsetStatus,String),String>{
    *stage="F1/21 · estado";
    let initial=connected_status(link,pid,cancel)?;
    let slot=initial.active_eq_slot.ok_or("Posição EQ ativa desconhecida.")?;
    *stage="A7/04 · leitura EQ";
    check_cancel(cancel)?;
    let req=eq::encode_get_settings(slot)?;
    let reply=link.transact(&req,true)?.ok_or("Sem leitura de confirmação EQ.")?;
    let mut actual=eq::parse_settings(&reply,slot)?;
    let mut factory=false;
    if actual.first_point_disabled{
        if !matches!(slot,2|3)||!actual.bands.is_empty()||(reply.get(2)!=Some(&0)&&reply.get(2)!=Some(&((slot<<4)|7))){
            return Err("A posição EQ ativa não tem uma configuração de referência verificável.".into())
        }
        *stage="A7/04 · referência EQ";
        let copy=slot+2;
        check_cancel(cancel)?;
        let req=eq::encode_get_settings(copy)?;
        let reply=link.transact(&req,true)?.ok_or("Sem leitura da referência EQ de fábrica.")?;
        actual=eq::parse_settings(&reply,copy)?;
        if reply.get(2)!=Some(&((copy<<4)|7))||actual.first_point_disabled{return Err("A referência EQ de fábrica não foi confirmada.".into())}
        factory=true;
    }else if reply.get(2)!=Some(&((slot<<4)|7)){
        return Err("Identidade/formato EQ não confirmado.".into())
    }
    let same_slot=slot==draft_slot;
    let expected_plan=if same_slot{Some(eq::encode_live(slot,expected)?)}else{None};
    let params_match=same_slot&&actual.bands==expected.bands&&
        actual.band_indices.iter().copied().eq(0..expected.bands.len() as u8);
    let indices=if actual.bands.is_empty(){vec![0]}else{actual.band_indices.clone()};
    let mut coeff_match=expected_plan.as_ref().is_some_and(|p|p.iter().filter(|x|x.get(1)==Some(&0x02)).count()==indices.len()*eq::SAMPLE_RATES.len());
    *stage="A7/05 · leitura de coeficientes";
    for index in indices{
        for (rate,_) in eq::SAMPLE_RATES{
            check_cancel(cancel)?;
            let req=eq::encode_get_coeff(slot,rate,index)?;
            let reply=link.transact(&req,true)?.ok_or("Sem leitura de confirmação dos coeficientes EQ.")?;
            let got=eq::parse_coeff(&reply,slot,rate,index)?;
            if let Some(plan)=expected_plan.as_ref(){
                let want=plan.iter().find(|p|p.get(1)==Some(&0x02)&&p.get(3)==Some(&rate)&&p.get(4)==Some(&index));
                coeff_match&=want.is_some_and(|p|got.iter().zip(p[5..].chunks_exact(4)).all(|(x,b)|x.to_bits()==u32::from_le_bytes([b[0],b[1],b[2],b[3]])));
            }
        }
    }
    let mut uid_match=None;
    if !factory{
        *stage="A7/04 · leitura de identificador";
        check_cancel(cancel)?;
        let req=eq::encode_get_metadata(slot)?;
        let reply=link.transact(&req,true)?.ok_or("Sem leitura de confirmação dos metadados EQ.")?;
        let uid=eq::parse_metadata(&reply,slot)?;
        if same_slot&&!uid.is_empty(){uid_match=Some(uid==expected.preset_uid()?);}
    }
    *stage="F1/21 · confirmação final";
    let status=connected_status(link,pid,cancel)?;
    if status.active_eq_slot!=Some(slot){return Err("A posição EQ mudou durante a confirmação.".into())}
    let mut lines=vec![
        localized_fmt(lang,"EQ físico ativo: {0} · {1} bandas.",&[&slot.to_string(),&actual.bands.len().to_string()]),
        tr(lang,if factory{"Configuração de referência de fábrica."}else{"Configuração atribuída à posição física."}).to_owned(),
        localized_fmt(lang,"Posição do rascunho local: {0}.",&[&draft_slot.to_string()]),
    ];
    let cmp=|v:bool|tr(lang,if v{"Iguais"}else{"Diferentes"});
    if same_slot{
        lines.push(localized_fmt(lang,"Parâmetros: {0}. Coeficientes: {1}. Identificador guardado: {2}.",
            &[cmp(params_match),cmp(coeff_match),uid_match.map_or(tr(lang,"Desconhecido"),cmp)]));
    }else{lines.push(tr(lang,"Posições diferentes; não comparadas.").to_owned());}
    for (&index,band) in actual.band_indices.iter().zip(&actual.bands){
        let filter=tr(lang,match band.filter{eq::EqFilter::Peak=>"Peak",eq::EqFilter::LowShelf=>"LowShelf",eq::EqFilter::HighShelf=>"HighShelf"});
        lines.push(localized_fmt(lang,"Banda {0}: {1}, {2} Hz, {3} dB, Q {4}",
            &[&(index+1).to_string(),filter,&band.freq_hz.to_string(),&band.gain_db.to_string(),&band.q.to_string()]));
    }
    lines.push(tr(lang,"Leitura concluída; nenhuma alteração enviada nem aplicada ao rascunho.").to_owned());
    Ok((status,lines.join("\r\n")))
}

fn live_sidetone(link:&mut impl ReportLink,pid:u16,enabled:bool,percent:u8,cancel:&AtomicBool,wrote:&mut bool)->Result<(HeadsetStatus,String),String>{
    let before=connected_status(link,pid,cancel)?;
    let enc=before.noise_cancellation.ok_or("Estado do cancelamento de ruído desconhecido.")?;
    // Freeze ENC to the fresh observed value: this action can only affect sidetone.
    let desired=MicSettings{sidetone_enabled:enabled,sidetone_percent:percent,noise_cancellation:enc};
    let pending=desired.encode_changes(&before)?;
    if pending.is_empty(){return Ok((before,"Retorno de voz já corresponde ao estado lido; sem alteração.".into()))}
    if pending.len()!=1||pending[0].get(1)!=Some(&0x34){return Err("Passo do retorno de voz não autorizado.".into())}
    let packet=&pending[0];
    write_domain_step(link,pid,packet,cancel,wrote)?;
    let status=wait_verified_status(link,pid,cancel,|s|verify_mic_step(&before,s,packet))?;
    Ok((status,"Um passo do retorno de voz confirmado por leitura; consulta o nível atual antes de repetir manualmente.".into()))
}
fn live_enc(link:&mut impl ReportLink,pid:u16,enabled:bool,cancel:&AtomicBool,wrote:&mut bool)->Result<(HeadsetStatus,String),String>{
    let before=connected_status(link,pid,cancel)?;
    let old=before.noise_cancellation.ok_or("Estado do cancelamento de ruído desconhecido.")?;
    if old==enabled{return Ok((before,"Cancelamento de ruído já corresponde ao estado lido; sem alteração.".into()))}
    let packet=[0xf1,0x36,u8::from(enabled)];
    write_domain_step(link,pid,&packet,cancel,wrote)?;
    let status=wait_verified_status(link,pid,cancel,|s|verify_mic_step(&before,s,&packet))?;
    Ok((status,"Estado do cancelamento de ruído confirmado por leitura; áudio físico não verificado.".into()))
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn no_live_by_default(){let mut a=AppState::new();assert!(!a.is_live());assert!(a.status.battery_percent.is_none());assert!(a.apply_live(false).is_err());assert!(a.apply_simulated().is_ok());assert!(!a.is_live());}
    #[test]fn undo_local(){let mut a=AppState::new();let d=a.draft.clone();let mut b=d.clone();b.name="Teste".into();a.replace_draft(b).unwrap();a.undo().unwrap();assert_eq!(a.draft,d);}
    #[test]fn rule_no_hardware(){let mut a=AppState::new();a.add_rule("GAME.EXE",1).unwrap();assert!(a.observe_foreground("game.exe").unwrap().is_none());a.auto_profiles=true;assert!(a.observe_foreground("game.exe").unwrap().is_some());assert_eq!(a.selected_index,1);assert!(a.observe_foreground("game.exe").unwrap().is_none());assert!(!a.is_live());}
    #[test]fn invalid_rules_and_profile(){let mut a=AppState::new();assert!(a.add_rule("../game.exe",0).is_err());assert!(a.add_rule("game.exe",999).is_err());assert!(a.save_profile("").is_err());assert!(a.delete_profile(99).is_err());}
    #[test]fn diff_and_rename(){let mut a=AppState::new();let mut d=a.draft.clone();d.active_eq_slot=2;a.replace_draft(d).unwrap();assert!(a.compare().contains("EQ"));a.save_profile("Teste").unwrap();assert!(a.compare().starts_with("Sem"));let i=a.selected_index;a.rename_profile(i,"Novo").unwrap();assert_eq!(a.profiles[i].name,"Novo");}
    #[test]fn whole_local_workflow_never_reaches_physical_boundary(){
        let mut a=AppState::new();let unknown=HeadsetStatus::default();
        assert_eq!(a.status,unknown);assert!(!LIVE_BUILD_ENABLED);assert!(a.connect_live(true).is_err());
        assert!(a.set_auto_apply_live(true).is_err());assert!(a.refresh_live(true).is_err());
        assert!(a.apply_live(true).is_err());assert!(a.apply_simulated().is_ok());
        let before=a.draft.clone();let mut imported=before.clone();imported.name="Importado".into();
        let data=serde_json::to_vec(&imported).unwrap();
        let parsed:Profile=serde_json::from_slice(&data).unwrap();a.replace_draft(parsed).unwrap();
        assert_eq!(a.profiles.len(),3);assert_eq!(a.profiles[0],before);
        a.undo().unwrap();assert_eq!(a.draft,before);a.save_profile("Biblioteca 4").unwrap();
        assert_eq!(a.profiles.len(),4);assert_eq!(a.draft.eq_presets.len(),3);
        let mut edited=a.draft.clone();edited.mic.noise_cancellation=true;a.replace_draft(edited.clone()).unwrap();
        assert!(a.history_summary().contains("Cancelamento"));
        let backup=a.store();backup.validate().unwrap();let mut restored=AppState::new();restored.install_store(backup);
        assert_eq!(restored.draft,edited);assert_eq!(restored.status,unknown);
        a.disconnect_live();assert_eq!(a.status,unknown);assert!(!a.is_live());
    }
    #[test]fn local_rules_protect_pinned_and_dirty_drafts(){
        let mut a=AppState::new();a.auto_profiles=true;a.add_rule("jogo.exe",1).unwrap();
        a.select_profile(2).unwrap();assert!(a.manual_override());
        assert!(a.observe_foreground("jogo.exe").unwrap().is_none());assert_eq!(a.selected_index,2);
        a.set_manual_override(false);a.observe_foreground("JOGO.EXE").unwrap();assert_eq!(a.selected_index,1);
        let mut d=a.draft.clone();d.mic.noise_cancellation=true;a.replace_draft(d.clone()).unwrap();
        a.add_rule("editor.exe",0).unwrap();assert!(a.observe_foreground("editor.exe").unwrap().is_none());assert_eq!(a.draft,d);
        a.undo().unwrap();assert!(a.manual_override());assert!(a.observe_foreground("editor.exe").unwrap().is_none());a.set_manual_override(false);assert!(a.observe_foreground("editor.exe").unwrap().is_some());assert_eq!(a.selected_index,0);
        assert!(!a.is_live());assert_eq!(a.status,HeadsetStatus::default());
    }
    #[test]fn compare_saved_values_not_current_draft(){
        let mut a=AppState::new();a.profiles[1].lighting.brightness=71;
        a.draft.lighting.brightness=29;
        let s=a.compare_profiles(0,1).unwrap();assert!(s.contains("50 → 71"));assert!(s.contains("1 → 2"));assert!(!s.contains("29"));
        assert_eq!(a.compare_profiles(0,0).unwrap(),"Sem diferenças.");assert!(a.compare_profiles(0,99).is_err());
    }
    #[test]fn empty_response_must_prove_flat_marker_and_slot(){
        let p=EqPreset::default();let mut reply=eq::encode_save(2,&p).unwrap()[0].clone();reply[1]=0x04;
        assert!(verify_eq_read(2,&p,&reply).is_ok());
        reply[3]=0;assert!(verify_eq_read(2,&p,&reply).is_err());
        reply[2]=0;assert!(verify_eq_read(2,&p,&reply).is_err());
    }
    #[test]fn select_immediately_checks_headset_state(){
        struct Synthetic{ops:Vec<(Vec<u8>,bool)>, returned:u8}
        impl ReportLink for Synthetic{
            fn transact(&mut self, data:&[u8], reply:bool)->Result<Option<Vec<u8>>,String>{
                self.ops.push((data.to_vec(),reply));
                if !reply{return Ok(None)}
                if data!=[0xF1,0x21]{return Err("unexpected".into())}
                let mut b=vec![0;63];b[..2].copy_from_slice(data);b[5]=self.returned;Ok(Some(b))
            }
        }
        let mut t=Synthetic{ops:vec![],returned:2};
        let cancel=AtomicBool::new(false);
        assert_eq!(select_and_confirm(&mut t,2,&cancel).unwrap().active_eq_slot,Some(2));
        assert_eq!(t.ops,vec![(vec![0xA7,7,2],false),(vec![0xF1,0x21],true)]);
        t.returned=1;assert!(select_and_confirm(&mut t,2,&cancel).is_err());
        let before=t.ops.len();assert!(select_and_confirm(&mut t,1,&cancel).is_err());assert_eq!(t.ops.len(),before);
    }
    #[test]fn relative_mic_requires_exact_observed_effect(){
        let before=HeadsetStatus{connected:Some(true),sidetone_enabled:Some(true),sidetone_raw:Some(55),sidetone_percent:Some(10),noise_cancellation:Some(false),..Default::default()};
        let op=[0xF1,0x34,2,5];
        assert!(!verify_mic_step(&before,&before,&op).unwrap());
        let mut after=before.clone();after.noise_cancellation=Some(true);assert!(verify_mic_step(&before,&after,&op).is_err());
        after=before.clone();after.sidetone_raw=Some(65);after.sidetone_percent=Some(30);assert!(verify_mic_step(&before,&after,&op).is_err());
        after.sidetone_raw=Some(60);after.sidetone_percent=Some(20);assert!(verify_mic_step(&before,&after,&op).unwrap());
        after.connected=Some(false);assert!(verify_mic_step(&before,&after,&op).is_err());
    }
    #[test]fn undo_recovers_selection_and_tracks_library_changes(){
        let mut a=AppState::new();a.select_profile(1).unwrap();a.select_profile(2).unwrap();
        a.rename_profile(1,"Jogos novos").unwrap();a.undo().unwrap();
        assert_eq!(a.profiles[a.selected_index].name,"Jogos novos");assert_eq!(a.draft.name,"Jogos");
        a.select_profile(1).unwrap();a.delete_profile(1).unwrap();
        let fallback=a.selected_index;a.undo().unwrap();
        assert_eq!(a.selected_index,fallback);assert_eq!(a.draft.name,"Jogos novos");
        assert!(!a.profiles.iter().any(|p|p.name=="Jogos novos"));
        a.store().validate().unwrap();
    }
    #[test]fn delete_keeps_unsaved_draft_and_reindexes_rules(){
        let mut a=AppState::new();a.select_profile(1).unwrap();
        let mut d=a.draft.clone();d.lighting.brightness=71;a.replace_draft(d.clone()).unwrap();
        a.add_rule("música.exe",2).unwrap();
        a.delete_profile(1).unwrap();assert_eq!(a.draft,d);assert_eq!(a.rules[0].profile_index,1);
        assert!(a.delete_profile(1).is_err());a.store().validate().unwrap();
    }
    #[test]fn overwrite_requires_confirmation_and_names_match_accented_case(){
        let mut a=AppState::new();
        assert_eq!(a.profile_index_by_name(" MÚSICA "),Some(2));
        let before=a.profiles.clone();let draft=a.draft.clone();
        assert!(a.save_profile(" MÚSICA ").is_err());assert_eq!(a.profiles,before);assert_eq!(a.draft,draft);
        a.save_profile_with_overwrite(" MÚSICA ",true).unwrap();
        assert_eq!(a.selected_index,2);assert_eq!(a.profiles.len(),3);assert_eq!(a.profiles[2].name,"MÚSICA");
        assert!(a.save_profile("\nNome").is_err());
        assert!(a.rename_profile(1,"música").is_err());
        a.undo().unwrap();assert_eq!(a.selected_index,0);
        a.store().validate().unwrap();
    }
    #[test]fn rules_unicode_and_noncanonical_restores(){
        let mut a=AppState::new();a.add_rule(" Áudio.EXE ",1).unwrap();a.add_rule("áUDIO.exe",2).unwrap();
        assert_eq!(a.rules.len(),1);assert_eq!(a.rules[0].profile_index,2);assert!(a.add_rule("game.exe\n",0).is_err());
        a.set_auto_profiles(true);assert!(a.observe_foreground("ÁUDIO.EXE").unwrap().is_some());assert_eq!(a.selected_index,2);
        // Updating the active application's rule must re-arm even while focus stays put.
        a.add_rule("ÁUDIO.exe",1).unwrap();assert!(a.observe_foreground("ÁUDIO.exe").unwrap().is_some());assert_eq!(a.selected_index,1);
        let mut store=a.store();store.rules[0].executable=" x.exe ".into();assert!(store.validate().is_err());
        let mut store=a.store();store.profiles[1].name="MÚSICA".into();assert!(store.validate().is_err());
        let mut store=a.store();store.profiles[0].name="  Equilibrado".into();assert!(store.validate().is_err());
        assert!(!a.is_live());
    }
    #[test]fn limits_and_legacy_history(){
        let mut a=AppState::new();
        for n in 0..MAX_HISTORY+6{let mut p=a.draft.clone();p.lighting.brightness=n as u8;a.replace_draft(p).unwrap();}
        assert_eq!(a.history.len(),MAX_HISTORY);assert_eq!(a.history_selected.len(),MAX_HISTORY);
        let mut legacy=a.store();legacy.history_selected.clear();legacy.validate().unwrap();
        let mut restored=AppState::new();restored.install_store(legacy);assert_eq!(restored.history_selected,vec![None;MAX_HISTORY]);
        for _ in 0..MAX_HISTORY{restored.undo().unwrap();}assert!(restored.undo().is_err());
        for i in a.profiles.len()..MAX_PROFILES{a.save_profile(&format!("Teste {i}")).unwrap()}
        assert!(a.save_profile("Excesso").is_err());assert_eq!(a.profiles.len(),MAX_PROFILES);
        for i in 0..MAX_RULES{a.add_rule(&format!("test{i}.exe"),0).unwrap();}
        assert!(a.add_rule("excesso.exe",0).is_err());
        assert!(a.add_rule("TEST0.EXE",1).is_ok());assert_eq!(a.rules.len(),MAX_RULES);
        a.store().validate().unwrap();
    }
    // Real storage fixtures only under this project's pre-existing target dir.
    // Unique files, no new directories, no use of real user settings.
    struct LocalFixtures{root:PathBuf,prefix:String,files:Vec<PathBuf>}
    impl LocalFixtures{
        fn new()->Self{
            let manifest=Path::new(env!("CARGO_MANIFEST_DIR")).canonicalize().unwrap();
            let root=manifest.join("target").canonicalize().unwrap();
            assert!(root.starts_with(&manifest)&&root!=manifest&&root.is_dir(),"fixture directory outside project");
            static ID:std::sync::atomic::AtomicU64=std::sync::atomic::AtomicU64::new(0);
            let id=ID.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
            let now=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
            Self{root,prefix:format!("scape-test-{}-{now}-{id}",std::process::id()),files:Vec::new()}
        }
        fn reserve(&mut self,name:&str)->PathBuf{
            let p=self.root.join(format!("{}-{name}",self.prefix));
            fs::OpenOptions::new().create_new(true).write(true).open(&p).unwrap();
            self.files.push(p.clone());p
        }
        fn config(&mut self)->PathBuf{
            let p=self.reserve("config.json");
            let lock=lock_path(&p);fs::OpenOptions::new().create_new(true).write(true).open(&lock).unwrap();
            self.files.push(lock);p
        }
    }
    impl Drop for LocalFixtures{fn drop(&mut self){for p in &self.files{let _=fs::remove_file(p);}}}
    #[test]fn public_first_run_english_and_saved_preferences_unchanged(){
        let mut f=LocalFixtures::new();let config=f.config();
        fs::remove_file(&config).unwrap();
        let mut a=AppState::load_from_path(config.clone()).unwrap();
        assert_eq!(a.language(),UiLanguage::En);
        assert!(a.storage_recovery_notice().is_none());
        a.set_language(UiLanguage::PtPt);a.persist_appearance().unwrap();drop(a);
        let b=AppState::load_from_path(config).unwrap();
        assert_eq!(b.language(),UiLanguage::PtPt);
    }
    #[test]fn real_local_storage_lock_atomic_overwrite_and_roundtrip(){
        let mut f=LocalFixtures::new();let config=f.config();let backup=f.reserve("backup.json");let profile=f.reserve("profile.json");
        write_json(&config,&AppState::new().store()).unwrap();
        let mut a=AppState::load_from_path(config.clone()).unwrap();assert!(a.storage_recovery_notice().is_none());
        assert!(AppState::load_from_path(config.clone()).is_err());
        a.set_auto_profiles(true);a.select_profile(1).unwrap();a.add_rule("ÁUDIO.EXE",2).unwrap();
        let mut d=a.draft.clone();d.lighting.brightness=61;a.replace_draft(d).unwrap();a.persist().unwrap();
        let mut d=a.draft.clone();d.lighting.brightness=73;a.replace_draft(d.clone()).unwrap();a.persist().unwrap();
        a.backup(&backup).unwrap();a.export_profile(&profile).unwrap();assert!(a.export_profile(&config).is_err());
        drop(a);
        let mut b=AppState::load_from_path(config.clone()).unwrap();
        assert_eq!(b.draft,d);assert_eq!(b.selected_index,1);assert!(b.manual_override());assert!(b.auto_profiles);
        assert_eq!(b.rules.len(),1);assert_eq!(b.status,HeadsetStatus::default());
        b.select_profile(0).unwrap();b.import_profile(&profile).unwrap();assert_eq!(b.draft,d);
        b.undo().unwrap();assert_eq!(b.selected_index,0);assert_eq!(b.draft,b.profiles[0]);
        b.restore(&backup).unwrap();assert_eq!(b.draft,d);assert_eq!(b.selected_index,1);
        b.store().validate().unwrap();
    }
    #[test]fn corrupt_config_recovery_keeps_original_and_supports_separate_backup(){
        let mut f=LocalFixtures::new();let config=f.config();let backup=f.reserve("recovery.json");
        let bad=b"not a JSON configuration";fs::write(&config,bad).unwrap();
        let mut a=AppState::load_from_path(config.clone()).unwrap();
        assert!(a.storage_recovery_notice().is_some());assert!(a.persist().is_err());assert!(a.backup(&config).is_err());
        let alternate_spelling=config.parent().unwrap().join(config.file_name().unwrap().to_string_lossy().to_uppercase());
        assert!(a.export_profile(&alternate_spelling).is_err());assert!(a.backup(&lock_path(&config)).is_err());
        a.save_profile("Recuperado").unwrap();a.backup(&backup).unwrap();
        let store:Store=read_json(&backup).unwrap();store.validate().unwrap();
        a.restore(&backup).unwrap();assert!(a.storage_recovery_notice().is_some());assert!(a.persist().is_err());
        assert_eq!(fs::read(&config).unwrap().as_slice(),bad);
    }
    #[test]fn malformed_import_and_failed_restore_do_not_modify_the_draft(){
        let mut f=LocalFixtures::new();let bad=f.reserve("bad.json");
        let mut a=AppState::new();let before=a.store();
        fs::write(&bad,b"{").unwrap();assert!(a.import_profile(&bad).is_err());assert!(a.restore(&bad).is_err());
        fs::OpenOptions::new().write(true).open(&bad).unwrap().set_len(MAX_FILE+1).unwrap();
        assert!(a.import_profile(&bad).is_err());assert!(a.restore(&bad).is_err());
        assert_eq!(serde_json::to_value(a.store()).unwrap(),serde_json::to_value(before).unwrap());
    }
    #[test]fn reset_changes_only_draft_and_is_undoable(){
        let mut a=AppState::new();a.select_profile(2).unwrap();
        let before=a.profiles.clone();let mut d=a.draft.clone();d.lighting.brightness=91;a.replace_draft(d.clone()).unwrap();
        a.set_auto_profiles(true);a.reset_draft();assert_eq!(a.profiles,before);assert_eq!(a.selected_index,2);
        assert_eq!(a.draft.name,d.name);assert_eq!(a.draft.lighting,LightingSettings::default());
        assert!(a.manual_override());assert_eq!(a.status,HeadsetStatus::default());a.undo().unwrap();assert_eq!(a.draft,d);
    }
    #[test]fn appearance_is_global_and_never_mutates_audio_profile_or_history(){
        let mut a=AppState::new();a.set_auto_profiles(true);a.select_profile(1).unwrap();
        let mut d=a.draft.clone();d.lighting.brightness=71;a.replace_draft(d).unwrap();
        a.add_rule("jogo.exe",2).unwrap();a.apply_simulated().unwrap();
        let state_without_appearance=|a:&AppState|{
            let mut s=serde_json::to_value(a.store()).unwrap();
            s.as_object_mut().unwrap().remove("appearance");s
        };
        let before=state_without_appearance(&a);let status=a.status.clone();let applies=a.simulated_applies;
        for theme in AppearanceTheme::ALL{for language in UiLanguage::ALL{
            a.set_theme(theme);a.set_animations(false);a.set_language(language);
            assert_eq!(a.appearance(),AppearancePrefs{theme,animations:false,language});assert_eq!(a.language(),language);
            assert_eq!(state_without_appearance(&a),before);
            assert_eq!(a.status,status);assert_eq!(a.simulated_applies,applies);assert!(!a.is_live());
            assert!(serde_json::to_value(&a.draft).unwrap().get("appearance").is_none());
            a.set_appearance(AppearancePrefs::default());
            assert_eq!(state_without_appearance(&a),before);
        }}
    }
    #[test]fn old_appearance_json_and_invalid_values(){
        let mut json=serde_json::to_value(AppState::new().store()).unwrap();
        json.as_object_mut().unwrap().remove("appearance");
        let old:Store=serde_json::from_value(json.clone()).unwrap();old.validate().unwrap();
        let mut fresh=AppState::new();fresh.install_store(old.clone());
        assert_eq!(fresh.appearance(),AppearancePrefs::default());
        let chosen=AppearancePrefs{theme:AppearanceTheme::PulseControl,animations:false,language:UiLanguage::Fr};
        fresh.set_appearance(chosen);fresh.install_store(old);
        assert_eq!(fresh.appearance(),chosen);
        for bad in [
            serde_json::json!({"theme":"other","animations":true}),
            serde_json::json!({"theme":"spectrum_studio","animations":"false"}),
            serde_json::json!({"theme":"aurora_glass","animations":true,"other":true}),
            serde_json::json!({"theme":"aurora_glass","animations":true,"language":"pt-BR"}),
            serde_json::json!({"theme":"aurora_glass","animations":true,"language":null}),
            serde_json::Value::Null,
        ]{
            let mut malformed=json.clone();malformed["appearance"]=bad;
            assert!(serde_json::from_value::<Store>(malformed).is_err());
        }
        let mut partial=json;partial["appearance"]=serde_json::json!({"animations":false});
        let p:Store=serde_json::from_value(partial).unwrap();
        assert_eq!(p.appearance,Some(AppearancePrefs{theme:AppearanceTheme::AuroraGlass,animations:false,language:UiLanguage::PtPt}));
    }
    #[test]fn appearance_persist_and_backup_roundtrip_existing_local_fixtures(){
        let mut f=LocalFixtures::new();let config=f.config();let backup=f.reserve("appearance-backup.json");let legacy=f.reserve("legacy.json");
        let mut old_json=serde_json::to_value(AppState::new().store()).unwrap();
        old_json.as_object_mut().unwrap().remove("appearance");
        write_json(&config,&old_json).unwrap();write_json(&legacy,&old_json).unwrap();
        let mut a=AppState::load_from_path(config.clone()).unwrap();
        assert!(a.storage_recovery_notice().is_none());assert_eq!(a.appearance(),AppearancePrefs::default());
        for (i,theme) in AppearanceTheme::ALL.into_iter().enumerate(){for (j,language) in UiLanguage::ALL.into_iter().enumerate(){
            let prefs=AppearancePrefs{theme,animations:(i+j)%2==0,language};
            a.set_appearance(prefs);a.persist_appearance().unwrap();drop(a);
            a=AppState::load_from_path(config.clone()).unwrap();
            assert!(a.storage_recovery_notice().is_none());assert_eq!(a.appearance(),prefs);
            assert!(AppState::load_from_path(config.clone()).is_err());
        }}
        let prefs=AppearancePrefs{theme:AppearanceTheme::PulseControl,animations:false,language:UiLanguage::It};
        a.set_appearance(prefs);a.backup(&backup).unwrap();
        a.set_appearance(AppearancePrefs::default());a.restore(&backup).unwrap();assert_eq!(a.appearance(),prefs);
        a.restore(&legacy).unwrap();assert_eq!(a.appearance(),prefs);
    }
    #[test]fn malformed_appearance_keeps_original_in_recovery_and_never_writes_config(){
        let mut f=LocalFixtures::new();let config=f.config();let backup=f.reserve("theme-recovery.json");
        let mut json=serde_json::to_value(AppState::new().store()).unwrap();
        json["appearance"]=serde_json::json!({"theme":"not_a_theme","animations":true});
        write_json(&config,&json).unwrap();let before=fs::read(&config).unwrap();
        let mut a=AppState::load_from_path(config.clone()).unwrap();
        assert!(a.storage_recovery_notice().is_some());assert_eq!(a.appearance(),AppearancePrefs::default());
        a.set_theme(AppearanceTheme::SpectrumStudio);a.set_animations(false);a.set_language(UiLanguage::De);
        assert!(a.persist_appearance().is_err());assert!(a.persist().is_err());
        assert_eq!(fs::read(&config).unwrap(),before);
        a.backup(&backup).unwrap();let saved:Store=read_json(&backup).unwrap();
        assert_eq!(saved.appearance,Some(a.appearance()));
    }
    #[test]fn preference_only_save_keeps_existing_audio_draft_and_settings_snapshot(){
        let mut f=LocalFixtures::new();let config=f.config();write_json(&config,&AppState::new().store()).unwrap();
        let mut a=AppState::load_from_path(config.clone()).unwrap();
        let disk_before:Store=read_json(&config).unwrap();
        a.select_profile(2).unwrap();let mut draft=a.draft.clone();draft.mic.noise_cancellation=true;a.replace_draft(draft.clone()).unwrap();
        a.add_rule("audio.exe",1).unwrap();
        a.set_theme(AppearanceTheme::SpectrumStudio);a.set_language(UiLanguage::Es);a.set_animations(false);
        a.persist_appearance().unwrap();
        let mut expected=disk_before;expected.appearance=Some(a.appearance());
        assert_eq!(serde_json::to_value(read_json::<Store>(&config).unwrap()).unwrap(),serde_json::to_value(expected).unwrap());
        assert_eq!(a.draft,draft);assert_eq!(a.selected_index,2);assert_eq!(a.rules.len(),1);
        // Ordinary explicit saving still persists the complete local Store.
        a.persist().unwrap();assert_eq!(serde_json::to_value(read_json::<Store>(&config).unwrap()).unwrap(),serde_json::to_value(a.store()).unwrap());
        // A malformed external replacement during this session must not be overwritten by preference save.
        let invalid=b"{ broken config";fs::write(&config,invalid).unwrap();assert!(a.persist_appearance().is_err());
        assert_eq!(fs::read(&config).unwrap().as_slice(),invalid);
    }
    #[test]fn preference_only_save_new_config_does_not_save_uncommitted_draft(){
        let mut f=LocalFixtures::new();let config=f.config();
        // This is the fixture's own reserved file; remove it to simulate first launch.
        fs::remove_file(&config).unwrap();
        let mut a=AppState::load_from_path(config.clone()).unwrap();assert!(a.storage_recovery_notice().is_none());
        a.select_profile(1).unwrap();let mut d=a.draft.clone();d.lighting.brightness=84;a.replace_draft(d.clone()).unwrap();
        a.set_theme(AppearanceTheme::PulseControl);a.set_language(UiLanguage::Fr);
        a.persist_appearance().unwrap();
        let mut expected=AppState::new().store();expected.appearance=Some(a.appearance());
        let stored:Store=read_json(&config).unwrap();
        assert_eq!(serde_json::to_value(stored).unwrap(),serde_json::to_value(expected).unwrap());assert_eq!(a.draft,d);
    }
    #[test]fn language_codes_stable_and_independent_from_theme_and_motion(){
        let mut a=AppState::new();assert_eq!(a.language(),UiLanguage::PtPt);
        let expected=["pt-PT","en","de","es","it","fr"];
        for (language,code) in UiLanguage::ALL.into_iter().zip(expected){
            assert_eq!(language.code(),code);
            assert_eq!(serde_json::to_value(language).unwrap(),serde_json::json!(code));
            for theme in AppearanceTheme::ALL{for motion in [false,true]{
                a.set_theme(theme);a.set_animations(motion);a.set_language(language);
                assert_eq!(a.appearance(),AppearancePrefs{theme,animations:motion,language});
                let s=serde_json::to_value(a.appearance()).unwrap();
                assert_eq!(serde_json::from_value::<AppearancePrefs>(s).unwrap(),a.appearance());
            }}
        }
    }
    #[test]fn localized_outputs_keep_user_names_and_profile_numbers_literal(){
        let mut a=AppState::new();a.rename_profile(0,"Nome {0}").unwrap();a.rename_profile(1,"Microfone {1}").unwrap();
        a.profiles[1].lighting.brightness=71;
        a.set_language(UiLanguage::En);
        let comparison=a.compare_profiles(0,1).unwrap();
        assert!(comparison.contains("Nome {0}"));assert!(comparison.contains("Microfone {1}"));assert!(comparison.contains("50 → 71"));
        let english=a.diagnostics();a.set_language(UiLanguage::PtPt);assert_ne!(english,a.diagnostics());a.set_language(UiLanguage::En);
        a.set_auto_profiles(true);a.add_rule("nome.exe",1).unwrap();
        let msg=a.observe_foreground("NOME.EXE").unwrap().unwrap();
        assert!(msg.contains("nome.exe"));assert!(msg.contains("Microfone {1}"));
        assert!(a.history_summary().contains("Nome {0}"));
    }
    #[test]fn simulated_state_cannot_start_a_hardware_job_even_if_user_confirms(){
        let mut a=AppState::new();
        assert!(!a.hardware_candidate()&&!a.hardware_busy());
        assert!(a.start_live_job(LiveCommand::Connect,true).is_err());
        assert!(a.start_live_job(LiveCommand::RgbEnabled(true),true).is_err());
        assert!(a.start_live_job(LiveCommand::RgbSave(rgb::FractalTheme::SummerSky.settings()),true).is_err());
        assert!(a.start_live_job(LiveCommand::Refresh,true).is_err());
        assert!(a.start_live_job(LiveCommand::EqSelect{slot:2},true).is_err());
        assert!(a.start_live_job(LiveCommand::EqSave{slot:2,preset:EqPreset::default()},true).is_err());
        assert!(!a.hardware_busy()&&!a.is_live());
        assert_eq!(a.status,HeadsetStatus::default());
    }

    struct FakeLive {
        slot:u8, lights:bool, sidetone:bool, raw:u8, enc:bool,
        writes:Vec<Vec<u8>>, target:Vec<Vec<u8>>, corrupt_coeff:bool,corrupt_uid:bool,
        unassigned:bool,select_mismatch:bool,queries:Vec<Vec<u8>>,
    }
    impl FakeLive{
        fn new(slot:u8)->Self{Self{slot,lights:false,sidetone:false,raw:50,enc:false,writes:vec![],target:vec![],corrupt_coeff:false,corrupt_uid:false,unassigned:false,select_mismatch:false,queries:vec![]}}
        fn status(&self)->Vec<u8>{
            let mut r=vec![0;63];r[0]=0xf1;r[1]=0x21;r[5]=self.slot;r[6]=u8::from(self.lights);
            r[14]=70;r[15]=u8::from(self.sidetone);r[16]=self.raw;r[19]=u8::from(self.enc);r
        }
    }
    impl ReportLink for FakeLive{
        fn transact(&mut self, data:&[u8], reply:bool)->Result<Option<Vec<u8>>,String>{
            if !reply{return Err("fake expected reply".into())}
            self.queries.push(data.to_vec());
            let out=match data{
                [0xf1,0x21]=>self.status(),
                [0xa7,0x04,slot,0]=>{
                    let mutated=self.writes.iter().any(|p|p.get(0..2)==Some(&[0xa7,0x01][..]));
                    let mut r=if mutated{self.target[0].clone()}
                        else if matches!(*slot,4|5){
                            let mut p=eq::encode_live(*slot-2,&eq::factory_presets()[usize::from(*slot-3)])?[0].clone();
                            p[2]=(*slot<<4)|7;p
                        }else if self.unassigned{
                            let mut p=vec![0;63];p[0]=0xa7;p
                        }else{eq::encode_live(*slot,&EqPreset::default())?[0].clone()};
                    r[1]=0x04;r
                }
                [0xa7,0x04,slot,1]=>{
                    let commit=self.target.last().ok_or("fake missing commit")?;
                    let mut r=vec![0xa7,0x04,*slot,commit[8]];
                    r.extend_from_slice(&commit[9..]);
                    if self.corrupt_uid{r[4]^=1;}
                    r
                }
                [0xa7,0x05,slot,rate,index]=>{
                    let p=self.target.iter().find(|p|p.get(1)==Some(&0x02)&&p[2..5]==[*slot,*rate,*index]).ok_or("coefficient not expected")?;
                    let mut r=vec![0;63];r[..6].copy_from_slice(&[0xa7,0x05,0,*slot,*rate,*index]);r[6..26].copy_from_slice(&p[5..25]);
                    if self.corrupt_coeff{r[6]^=1;}r
                }
                _=>return Err("unexpected fake query".into()),
            };
            Ok(Some(out))
        }
        fn select_eq(&mut self,data:&[u8])->Result<(),String>{
            self.writes.push(data.to_vec());
            match data{
                [0xa7,0x07,slot @ (2|3)]=>{if !self.select_mismatch{self.slot=*slot;}Ok(())}
                _=>Err("unexpected fake selection".into())
            }
        }
        fn mutate(&mut self,data:&[u8])->Result<Option<Vec<u8>>,String>{
            self.writes.push(data.to_vec());
            match data{
                [0xa4,0x04,v]=>self.lights=*v!=0,
                [0xf1,0x36,v]=>self.enc=*v!=0,
                [0xf1,0x34,1,1]=>self.sidetone=true,
                [0xf1,0x34,0,0]=>self.sidetone=false,
                [0xa7,0x01,..]|[0xa7,0x02,..]|[0xa7,0x03,_,1|2,..]=>{},
                _=>return Err("unexpected fake mutation".into()),
            }
            Ok(Some(vec![data[0],data[1],0]))
        }
    }
    #[test]fn real_domain_helpers_use_one_toggle_or_sidetone_step_only(){
        let cancel=AtomicBool::new(false);
        let mut f=FakeLive::new(1);let mut wrote=false;
        let (s,_)=live_rgb(&mut f,0x2001,true,&cancel,&mut wrote).unwrap();
        assert_eq!(s.lights_enabled,Some(true));assert!(wrote);assert_eq!(f.writes,vec![vec![0xa4,0x04,1]]);
        let mut wrote=false;
        live_rgb(&mut f,0x2001,true,&cancel,&mut wrote).unwrap();assert!(!wrote);assert_eq!(f.writes.len(),1);
        let (s,_)=live_enc(&mut f,0x2001,true,&cancel,&mut wrote).unwrap();
        assert_eq!(s.noise_cancellation,Some(true));assert_eq!(f.writes[1],vec![0xf1,0x36,1]);
        let (s,_)=live_sidetone(&mut f,0x2001,true,40,&cancel,&mut wrote).unwrap();
        assert_eq!(s.sidetone_enabled,Some(true));assert_eq!(s.sidetone_percent,Some(0));
        assert_eq!(f.writes[2],vec![0xf1,0x34,1,1]);assert_eq!(f.writes.len(),3);
        cancel.store(true,Ordering::Release);assert!(live_rgb(&mut f,0x2001,false,&cancel,&mut wrote).is_err());
        assert_eq!(f.writes.len(),3);
    }
    #[test]fn active_eq_mode_one_only_and_every_coefficient_readback_required(){
        let cancel=AtomicBool::new(false);let preset=eq::factory_presets()[1].clone();
        let mut f=FakeLive::new(2);let mut wrote=false;
        f.target=eq::encode_live(2,&preset).unwrap();
        assert!(live_eq_preview(&mut f,0x2001,1,&preset,&cancel,&mut wrote).is_err());
        assert!(!wrote&&f.writes.is_empty());
        let (s,_)=live_eq_preview(&mut f,0x2001,2,&preset,&cancel,&mut wrote).unwrap();
        assert_eq!(s.active_eq_slot,Some(2));assert!(wrote);assert_eq!(f.writes,f.target);
        assert!(f.writes.iter().all(|p|p[1]!=0x07&&(p[1]!=0x03||p[3]==1)));
        let mut f=FakeLive::new(2);f.target=eq::encode_live(2,&preset).unwrap();f.corrupt_coeff=true;
        let mut wrote=false;
        assert!(live_eq_preview(&mut f,0x2001,2,&preset,&cancel,&mut wrote).is_err());
        assert!(wrote);assert_eq!(f.writes,f.target);
    }
    #[test]fn eq_real_selection_only_editable_slots_and_no_unconfirmed_followup(){
        let cancel=AtomicBool::new(false);let mut f=FakeLive::new(1);let mut wrote=false;
        assert!(live_eq_select(&mut f,0x2001,1,&cancel,&mut wrote).is_err());
        assert!(!wrote&&f.writes.is_empty()&&f.queries.is_empty());
        let (s,_)=live_eq_select(&mut f,0x2001,2,&cancel,&mut wrote).unwrap();
        assert_eq!(s.active_eq_slot,Some(2));assert!(wrote);assert_eq!(f.writes,vec![vec![0xa7,0x07,2]]);
        assert_eq!(f.queries,vec![vec![0xf1,0x21],vec![0xf1,0x21]]);
        let mut wrote=false;live_eq_select(&mut f,0x2001,2,&cancel,&mut wrote).unwrap();assert!(!wrote);
        let mut f=FakeLive::new(1);f.select_mismatch=true;
        assert!(live_eq_select(&mut f,0x2001,3,&cancel,&mut wrote).is_err());
        assert!(wrote);assert_eq!(f.writes.len(),1);
    }
    #[test]fn eq_mode_two_save_only_active_slot_and_uid_readback(){
        let cancel=AtomicBool::new(false);let preset=eq::factory_presets()[1].clone();
        let mut f=FakeLive::new(1);let mut wrote=false;
        assert!(live_eq_save(&mut f,0x2001,1,&preset,&cancel,&mut wrote).is_err());
        assert!(live_eq_save(&mut f,0x2001,2,&preset,&cancel,&mut wrote).is_err());
        assert!(!wrote&&f.writes.is_empty());
        let mut f=FakeLive::new(2);f.unassigned=true;
        f.target=eq::encode_save(2,&preset).unwrap();
        let (status,_)=live_eq_save(&mut f,0x2001,2,&preset,&cancel,&mut wrote).unwrap();
        assert!(wrote);assert_eq!(status.active_eq_slot,Some(2));assert_eq!(f.writes,f.target);
        assert!(f.queries.contains(&vec![0xa7,0x04,4,0]));
        assert!(f.queries.contains(&vec![0xa7,0x04,2,1]));
        assert!(f.writes.iter().all(|p|p[1]!=0x07));
        let mut f=FakeLive::new(3);f.target=eq::encode_save(3,&preset).unwrap();f.corrupt_uid=true;let mut wrote=false;
        assert!(live_eq_save(&mut f,0x2001,3,&preset,&cancel,&mut wrote).is_err());
        assert!(wrote);assert_eq!(f.writes,f.target);
    }
    #[test]fn eq_inspection_reads_real_slot_without_any_mutation(){
        struct Inspector{plan:Vec<Vec<u8>>,queries:Vec<Vec<u8>>}
        impl ReportLink for Inspector{
            fn transact(&mut self,data:&[u8],reply:bool)->Result<Option<Vec<u8>>,String>{
                if !reply{return Err("inspection tried a mutation".into())}
                self.queries.push(data.to_vec());
                match data{
                    [0xf1,0x21]=>{let mut b=vec![0;63];b[..2].copy_from_slice(data);b[5]=2;Ok(Some(b))}
                    [0xa7,0x04,2,0]=>{let mut b=self.plan[0].clone();b[1]=0x04;Ok(Some(b))}
                    [0xa7,0x05,2,rate,index]=>{
                        let p=self.plan.iter().find(|p|p.get(1)==Some(&0x02)&&p[3..5]==[*rate,*index]).ok_or("missing fake coefficient")?;
                        let mut b=vec![0xa7,0x05,0,2,*rate,*index];b.extend_from_slice(&p[5..]);Ok(Some(b))
                    }
                    [0xa7,0x04,2,1]=>{
                        let p=self.plan.last().unwrap();let mut b=vec![0xa7,0x04,2,p[8]];b.extend_from_slice(&p[9..]);Ok(Some(b))
                    }
                    _=>Err("inspection tried unexpected command".into())
                }
            }
        }
        let preset=eq::community_preset(8).unwrap();
        let mut f=Inspector{plan:eq::encode_live(2,&preset).unwrap(),queries:vec![]};
        let cancel=AtomicBool::new(false);let mut stage="Pré-validação EQ";
        let (s,report)=live_eq_inspect(&mut f,0x2001,2,&preset,&cancel,&mut stage,UiLanguage::PtPt).unwrap();
        assert_eq!(s.active_eq_slot,Some(2));
        assert!(report.contains("Parâmetros: Iguais")&&report.contains("Coeficientes: Iguais"));
        assert!(f.queries.iter().all(|p|matches!(&p[..],[0xf1,0x21]|[0xa7,0x04,2,0|1]|[0xa7,0x05,2,_,_])));
        assert_eq!(f.queries.last().unwrap(),&vec![0xf1,0x21]);
    }
    struct FakeRgbSave{
        previous:Vec<u8>,desired:Vec<u8>,writes:Vec<Vec<u8>>,reads:usize,
        lights:bool,corrupt_after:bool,fail_at:Option<usize>,bad_before:bool,
    }
    impl FakeRgbSave{
        fn new(desired:&LightingSettings)->Self{
            fn header(s:&LightingSettings)->Vec<u8>{
                let plan=s.encode_device_save().unwrap();
                let mut r=vec![0xa4,0x05,0,48];
                r.extend_from_slice(&plan[1][3..51]);
                r
            }
            Self{previous:header(&rgb::FractalTheme::NorthernLights.settings()),desired:header(desired),
                writes:vec![],reads:0,lights:false,corrupt_after:false,fail_at:None,bad_before:false}
        }
    }
    impl ReportLink for FakeRgbSave{
        fn transact(&mut self,data:&[u8],reply:bool)->Result<Option<Vec<u8>>,String>{
            if !reply{return Err("unexpected fake query without reply".into())}
            match data{
                [0xf1,0x21]=>{
                    let mut r=vec![0;63];r[0]=0xf1;r[1]=0x21;r[5]=1;r[6]=u8::from(self.lights);
                    Ok(Some(r))
                }
                [0xa4,0x05,1,0,0]=>{
                    self.reads+=1;
                    if self.reads==1{
                        return Ok(Some(if self.bad_before{vec![0xa4,0x05,0,1]}else{self.previous.clone()}))
                    }
                    let mut r=self.desired.clone();
                    if self.corrupt_after{r[13]^=1;}
                    Ok(Some(r))
                }
                _=>Err("unexpected fake query".into()),
            }
        }
        fn mutate(&mut self,data:&[u8])->Result<Option<Vec<u8>>,String>{
            self.writes.push(data.to_vec());
            if self.fail_at==Some(self.writes.len()){return Err("uncertain fake ACK".into())}
            if data==[0xa4,0x04,1]{self.lights=true;}
            Ok(Some(vec![data[0],data[1],0]))
        }
    }
    #[test]fn rgb_save_separate_persistent_plan_and_verified_header(){
        let desired=rgb::FractalTheme::SummerSky.settings();
        let cancel=AtomicBool::new(false);let mut wrote=false;let mut f=FakeRgbSave::new(&desired);
        let (status,_)=live_rgb_save(&mut f,0x2001,&desired,&cancel,&mut wrote).unwrap();
        assert!(wrote);assert_eq!(f.writes,desired.encode_device_save().unwrap());
        assert_eq!(f.reads,2);assert_eq!(status.lights_enabled,Some(true));
        let mut f=FakeRgbSave::new(&desired);let mut wrote=false;f.corrupt_after=true;
        assert!(live_rgb_save(&mut f,0x2001,&desired,&cancel,&mut wrote).is_err());
        assert!(wrote);assert_eq!(f.writes,desired.encode_device_save().unwrap());
        let mut f=FakeRgbSave::new(&desired);let mut wrote=false;f.fail_at=Some(2);
        assert!(live_rgb_save(&mut f,0x2001,&desired,&cancel,&mut wrote).is_err());
        assert!(wrote);assert_eq!(f.writes.len(),2);assert_eq!(f.reads,1);
    }
    #[test]fn rgb_save_lava_preserves_mode_and_stock_identity_with_canonical_readback(){
        for theme in [rgb::FractalTheme::Campfire,rgb::FractalTheme::GlisteningIce]{
            let desired=theme.settings();
            let cancel=AtomicBool::new(false);let mut wrote=false;let mut f=FakeRgbSave::new(&desired);
            let plan=desired.encode_device_save().unwrap();
            let data=desired.encode_device_data().unwrap();
            assert_eq!(data[6],theme.official_id());assert_eq!(data[7],6);
            let (status,_)=live_rgb_save(&mut f,0x2001,&desired,&cancel,&mut wrote).unwrap();
            assert!(wrote);assert_eq!(f.writes,plan);assert_eq!(f.reads,2);
            assert_eq!(status.lights_enabled,Some(true));
        }
    }
    #[test]fn rgb_save_refuses_invalid_off_cancel_and_unreadable_baseline_without_writes(){
        let desired=rgb::FractalTheme::SummerSky.settings();
        let mut f=FakeRgbSave::new(&desired);let mut wrote=false;let cancel=AtomicBool::new(false);
        let mut off=desired.clone();off.enabled=false;
        let mut invalid_lava=rgb::FractalTheme::GlisteningIce.settings();invalid_lava.colors.pop();
        for settings in [&off,&invalid_lava]{
            assert!(live_rgb_save(&mut f,0x2001,settings,&cancel,&mut wrote).is_err());
            assert!(!wrote&&f.writes.is_empty()&&f.reads==0);
        }
        f.bad_before=true;
        assert!(live_rgb_save(&mut f,0x2001,&desired,&cancel,&mut wrote).is_err());
        assert!(!wrote&&f.writes.is_empty()&&f.reads==1);
        cancel.store(true,Ordering::Release);
        assert!(live_rgb_save(&mut f,0x2001,&desired,&cancel,&mut wrote).is_err());
        assert!(!wrote&&f.writes.is_empty()&&f.reads==1);
    }
    #[test]fn store_validation(){let mut s=AppState::new().store();assert!(s.validate().is_ok());s.version=999;assert!(s.validate().is_err());}
}
