//! Un programme qui change son icône sans arrêt ne fait pas repeindre la barre plus de dix fois par seconde.
//! Mesuré : trois mille changements en trois secondes prenaient 700 Mo à la barre, le temps que Windows rende les anciennes images.
use crate::M_AVIS;
use std::cell::Cell;
use std::time::Instant;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const ENTRE_DEUX: u128 = 100;
thread_local! {
    static DERNIERE: Cell<Option<Instant>> = const { Cell::new(None) };
    static MINUTERIE: Cell<(usize, isize)> = const { Cell::new((0, 0)) };
}
/// Du neuf près de l'heure : la barre le saura tout de suite, ou un peu plus tard si elle vient de l'apprendre.
pub fn prevenir(chef: isize) {
    let reste = DERNIERE.get().map_or(0, |d| ENTRE_DEUX.saturating_sub(d.elapsed().as_millis()));
    if reste == 0 {
        dire(chef);
    } else if MINUTERIE.get().0 == 0 {
        MINUTERIE.set((unsafe { SetTimer(None, 0, reste as u32, Some(echue)) }, chef));
    }
}
fn dire(chef: isize) {
    DERNIERE.set(Some(Instant::now()));
    let _ = unsafe { PostMessageW(Some(HWND(chef as _)), M_AVIS, WPARAM(0), LPARAM(0)) };
}
extern "system" fn echue(_: HWND, _: u32, n: usize, _: u32) {
    let _ = unsafe { KillTimer(None, n) };
    dire(MINUTERIE.take().1);
}
