//! Les touches multimédia du clavier et le petit lecteur de Windows (à côté du volume). Rien n'est chargé si ce module est éteint.
use crate::appli::{Geste, Nouvelle};
use crate::catalogue::{Mot, Titre};
use crate::images;
use crate::travail::Messager;
use windows::core::*;
use windows::Foundation::{TimeSpan, TypedEventHandler, Uri};
use windows::Media::*;
use windows::Storage::Streams::RandomAccessStreamReference;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;

pub struct Touches {
    c: SystemMediaTransportControls,
    jeton: i64,
    uri: Mot,
    nom: Mot,
}
impl Touches {
    pub fn nouvelles(f: HWND, m: &Messager<Nouvelle>) -> Option<Touches> {
        if f.is_invalid() {
            return None;
        }
        Self::brancher(f, m.clone()).ok()
    }
    fn brancher(f: HWND, m: Messager<Nouvelle>) -> Result<Touches> {
        let i: ISystemMediaTransportControlsInterop = factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()?;
        let c: SystemMediaTransportControls = unsafe { i.GetForWindow(f)? };
        // Rien ne se montre dans Windows tant qu'aucun titre n'est choisi.
        c.SetIsEnabled(false)?;
        c.SetIsPlayEnabled(true)?;
        c.SetIsPauseEnabled(true)?;
        c.SetIsNextEnabled(true)?;
        c.SetIsPreviousEnabled(true)?;
        let jeton = c.ButtonPressed(&TypedEventHandler::new(move |_, e: Ref<SystemMediaTransportControlsButtonPressedEventArgs>| {
            let g = match e.ok()?.Button()? {
                // Deux boutons distincts : « Pause » reçu deux fois ne relance pas la musique.
                SystemMediaTransportControlsButton::Play => Geste::Reprise,
                SystemMediaTransportControlsButton::Pause => Geste::Pause,
                SystemMediaTransportControlsButton::Next => Geste::Suivant,
                SystemMediaTransportControlsButton::Previous => Geste::Precedent,
                _ => return Ok(()),
            };
            m.dire(Nouvelle::Geste(g));
            Ok(())
        }))?;
        Ok(Touches { c, jeton, uri: "".into(), nom: "".into() })
    }
    pub fn montrer(&mut self, t: &Titre, joue: bool, position: u32) {
        let _ = self.remplir(t, joue, position);
    }
    /// Plus aucun titre : rien ne reste dans le petit lecteur de Windows.
    pub fn cacher(&mut self) {
        if self.uri.is_empty() {
            return;
        }
        (self.uri, self.nom) = ("".into(), "".into());
        let _ = self.c.DisplayUpdater().and_then(|u| {
            u.ClearAll()?;
            u.Update()
        });
        let _ = self.c.SetIsEnabled(false);
    }
    fn remplir(&mut self, t: &Titre, joue: bool, position: u32) -> Result<()> {
        self.c.SetIsEnabled(true)?;
        self.c.SetPlaybackStatus(if joue { MediaPlaybackStatus::Playing } else { MediaPlaybackStatus::Paused })?;
        let temps = |ms: u32| TimeSpan { Duration: ms as i64 * 10_000 };
        let d = SystemMediaTransportControlsTimelineProperties::new()?;
        d.SetEndTime(temps(t.duree))?;
        d.SetMaxSeekTime(temps(t.duree))?;
        d.SetPosition(temps(position))?;
        self.c.UpdateTimelineProperties(&d)?;
        if (&self.uri, &self.nom) == (&t.uri, &t.nom) {
            return Ok(());
        }
        (self.uri, self.nom) = (t.uri.clone(), t.nom.clone());
        let u = self.c.DisplayUpdater()?;
        u.ClearAll()?;
        u.SetType(MediaPlaybackType::Music)?;
        let m = u.MusicProperties()?;
        m.SetTitle(&HSTRING::from(&*t.nom))?;
        m.SetArtist(&HSTRING::from(&*t.artistes))?;
        m.SetAlbumTitle(&HSTRING::from(&*t.album))?;
        if let Some(a) = t.pochette.strip_prefix("image:").and_then(|i| images::adresse_spotify(i, 300)) {
            u.SetThumbnail(&RandomAccessStreamReference::CreateFromUri(&Uri::CreateUri(&HSTRING::from(a))?)?)?;
        }
        u.Update()
    }
}
impl Drop for Touches {
    fn drop(&mut self) {
        let _ = self.c.RemoveButtonPressed(self.jeton);
        let _ = self.c.SetIsEnabled(false);
    }
}
