//! Ce qu'un îlot contient : une suite de petits morceaux, mesurés puis peints dans l'ordre.
use smooth_compose::painter::Shared;
use smooth_compose::{Align, Bitmap, Painter, TextStyle};
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::{rect, Rect};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ton {
    Texte,
    Pale,
    Accent,
    Bon,
    Attention,
    Mauvais,
}

impl Ton {
    pub fn couleur(self, p: &Palette) -> Color {
        match self {
            Ton::Texte => p.text,
            Ton::Pale => p.dim,
            Ton::Accent => p.accent,
            Ton::Bon => p.good,
            Ton::Attention => p.warn,
            Ton::Mauvais => p.bad,
        }
    }
    /// Plus c'est chargé, plus ça se voit.
    pub fn charge(v: f32) -> Ton {
        if v >= 0.9 {
            Ton::Mauvais
        } else if v >= 0.75 {
            Ton::Attention
        } else {
            Ton::Accent
        }
    }
    pub fn batterie(pourcent: i32, en_charge: bool) -> Ton {
        match pourcent {
            _ if en_charge => Ton::Bon,
            0..=10 => Ton::Mauvais,
            11..=25 => Ton::Attention,
            _ => Ton::Texte,
        }
    }
}

#[derive(Clone)]
pub struct Img(pub Rc<Bitmap>);
impl PartialEq for Img {
    fn eq(&self, o: &Img) -> bool {
        Rc::ptr_eq(&self.0, &o.0)
    }
}

#[derive(Clone, PartialEq)]
pub enum Morceau {
    /// Texte, taille, graisse, ton, largeur au plus (0 : libre).
    Texte(String, f32, u16, Ton, f32),
    /// Texte à largeur fixe, pour que l'îlot ne bouge pas quand le nombre change.
    Fixe(String, f32, u16, Ton, f32),
    Icone(char, f32, Ton),
    Anneau(f32, Ton),
    /// Un nom tout petit au-dessus d'un nombre, dans une largeur fixe.
    Pile(String, String, Ton, f32),
    /// Un anneau avec une icône dedans : icône, part remplie, ton de l'anneau, diamètre.
    Rond(char, f32, Ton, f32),
    Image(Img, f32),
    Espace(f32),
}
use Morceau::*;

impl Morceau {
    pub fn largeur(&self, s: &Shared) -> f32 {
        match self {
            Texte(t, taille, gras, _, max) => {
                let l = s.measure(t, *taille, *gras, None).0.ceil() + 1.0;
                if *max > 0.0 {
                    l.min(*max)
                } else {
                    l
                }
            }
            Fixe(_, _, _, _, l) | Image(_, l) | Espace(l) | Pile(_, _, _, l) | Rond(_, _, _, l) => *l,
            Icone(_, t, _) => *t + 2.0,
            Anneau(..) => 16.0,
        }
    }
    fn peindre(&self, p: &mut Painter, a: Rect, pal: &Palette) {
        let style = |size, weight, ton: Ton| TextStyle { size, weight, align: Align::Left, color: ton.couleur(pal), wrap: false };
        match self {
            Texte(t, taille, gras, ton, _) | Fixe(t, taille, gras, ton, _) => p.text(t, a, style(*taille, *gras, *ton)),
            Icone(c, t, ton) => p.icon(*c, a, *t, ton.couleur(pal)),
            Anneau(v, ton) => p.ring(a.cx(), a.cy(), 6.5, 2.6, *v, ton.couleur(pal), pal.track),
            Pile(haut, bas, ton, _) => {
                let c = |size, weight, ton: Ton| TextStyle { size, weight, align: Align::Center, color: ton.couleur(pal), wrap: false };
                let m = a.cy();
                p.text(haut, rect(a.x - 4.0, m - 13.5, a.w + 8.0, 11.0), c(8.5, 600, Ton::Pale));
                p.text(bas, rect(a.x - 4.0, m - 3.5, a.w + 8.0, 16.0), c(12.5, 650, *ton));
            }
            Rond(c, v, ton, d) => {
                p.ring(a.cx(), a.cy(), d / 2.0 - 1.4, 2.4, *v, ton.couleur(pal), pal.track);
                p.icon(*c, a, d * 0.44, pal.text);
            }
            Image(i, l) => p.image(&i.0, a.center(*l, *l), 5.0, 1.0),
            Espace(_) => {}
        }
    }
}

pub fn largeur(m: &[Morceau], s: &Shared) -> f32 {
    m.iter().map(|m| m.largeur(s)).sum()
}
pub fn peindre(m: &[Morceau], p: &mut Painter, marge: f32, pal: &Palette) {
    let mut x = marge;
    for m in m {
        let l = m.largeur(p.shared());
        m.peindre(p, rect(x, 0.0, l, p.size.1), pal);
        x += l;
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn tons() {
        assert_eq!([Ton::charge(0.2), Ton::charge(0.8), Ton::charge(0.95)], [Ton::Accent, Ton::Attention, Ton::Mauvais]);
        assert_eq!([Ton::batterie(5, false), Ton::batterie(20, false), Ton::batterie(80, false), Ton::batterie(5, true)], [Ton::Mauvais, Ton::Attention, Ton::Texte, Ton::Bon]);
    }
    #[test]
    fn largeurs() {
        let s = smooth_compose::Gfx::fonts().unwrap();
        let long = Texte("Un titre de morceau vraiment très long".into(), 12.0, 600, Ton::Texte, 90.0);
        assert_eq!(long.largeur(&s), 90.0);
        let m = [Espace(8.0), Fixe("9 %".into(), 12.0, 400, Ton::Texte, 32.0), Anneau(0.5, Ton::Accent)];
        assert_eq!(largeur(&m, &s), 56.0);
    }
}
