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
    /// Le même, sans couleur quand tout va bien.
    pub fn calme(self) -> Ton {
        if self == Ton::Accent { Ton::Texte } else { self }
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
    /// Le logo de Windows.
    Logo(f32),
    /// Une icône avec un petit signe dans son coin, qui se lit sans la couleur : elle ne change pas la largeur.
    Marque(char, f32, Ton, Option<char>),
    /// Un nom tout petit au-dessus d'un nombre, dans une largeur fixe.
    Pile(String, String, Ton, f32),
    /// Un anneau avec une icône dedans : icône, part remplie, ton de l'anneau, diamètre, signe dans le coin.
    Rond(char, f32, Ton, f32, Option<char>),
    Image(Img, f32),
    /// Deux lignes : celle du haut, celle du bas, contre le bord droit ou non, largeur au plus (0 : libre).
    Double(String, String, bool, f32),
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
            Double(haut, bas, _, max) => {
                let l = s.measure(haut, 13.5, 650, None).0.max(s.measure(bas, 11.5, 400, None).0).ceil() + 1.0;
                if *max > 0.0 { l.min(*max) } else { l }
            }
            Fixe(_, _, _, _, l) | Image(_, l) | Espace(l) | Pile(_, _, _, l) | Rond(_, _, _, l, _) => *l,
            Icone(_, t, _) | Logo(t) | Marque(_, t, ..) => *t + 2.0,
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
                // Dans une barre haute, un peu plus grand.
                let plus = if a.h >= 46.0 { 1.0 } else { 0.0 };
                p.text(haut, rect(a.x - 4.0, m - 13.5 - 2.0 * plus, a.w + 8.0, 12.0), c(8.5 + plus, 600, Ton::Pale));
                p.text(bas, rect(a.x - 4.0, m - 3.5 - plus, a.w + 8.0, 18.0), c(12.5 + plus, 650, *ton));
            }
            Logo(t) => logo(p, a, *t, pal.text),
            Marque(c, t, ton, signe) => {
                p.icon(*c, a, *t, ton.couleur(pal));
                coin(p, a.cx() + t * 0.5, a.cy() + t * 0.42, *signe, *ton, pal);
            }
            Rond(c, v, ton, d, signe) => {
                p.ring(a.cx(), a.cy(), d / 2.0 - 1.4, 2.4, *v, ton.couleur(pal), pal.track);
                p.icon(*c, a, d * 0.44, pal.text);
                coin(p, a.cx() + d * 0.36, a.cy() + d * 0.36, *signe, *ton, pal);
            }
            Double(haut, bas, droite, _) => {
                let c = |size, weight, ton: Ton| TextStyle { size, weight, align: if *droite { Align::Right } else { Align::Left }, color: ton.couleur(pal), wrap: false };
                let m = a.cy();
                if bas.is_empty() {
                    return p.text(haut, a, c(13.5, 650, Ton::Texte));
                }
                p.text(haut, rect(a.x, m - 17.5, a.w, 19.0), c(13.5, 650, Ton::Texte));
                p.text(bas, rect(a.x, m + 0.5, a.w, 16.0), c(11.5, 450, Ton::Pale));
            }
            Image(i, l) => p.image(&i.0, a.center(*l, *l), if *l > 30.0 { 9.0 } else { 5.0 }, 1.0),
            Espace(_) => {}
        }
    }
}

/// Le logo de Windows : quatre petits carrés.
pub fn logo(p: &Painter, a: Rect, t: f32, c: Color) {
    let q = t * 0.46;
    for (x, y) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
        p.fill(rect(a.cx() - q - 0.6 + x * (q + 1.2), a.cy() - q - 0.6 + y * (q + 1.2), q, q), 1.6, c);
    }
}
/// Un petit signe dans un rond plein, au coin d'une icône.
fn coin(p: &Painter, x: f32, y: f32, signe: Option<char>, ton: Ton, pal: &Palette) {
    if let Some(s) = signe {
        p.circle(x, y, 5.5, ton.couleur(pal));
        p.icon(s, rect(x - 5.5, y - 5.5, 11.0, 11.0), 7.5, if pal.dark { Color::BLACK } else { Color::WHITE });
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
