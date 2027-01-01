//! Le dessin des logos : un appareil en trait lumineux, son pourcentage, sa jauge. Le même qu'avant, au point près.
use crate::base::{large, p};
use crate::sources::Batterie;
use std::sync::Once;
use windows::Win32::Graphics::GdiPlus::*;

/// La taille des logos et leur écart, en pixels à 100 %.
#[derive(Clone, Debug, PartialEq)]
pub struct Allure {
    /// Les icônes de Windows près de l'horloge.
    pub icone: i32,
    /// Entre deux logos.
    pub vide: f32,
    pub annonce: String,
}
const MINI: i32 = 14;
const MAXI: i32 = 32;
const ORIGINE: i32 = 20;
impl Allure {
    /// `taille` : celle choisie dans l'application, 0 pour suivre les icônes de la barre, -1 si rien n'est choisi.
    /// `titre` : TrayCompact change ces icônes et dit comment dans le titre de sa fenêtre cachée : « TC2 case barre icône même ». Rien : il n'est pas là.
    pub fn calculer(titre: Option<&str>, taille: i32) -> Allure {
        // D'une icône à la suivante. Ses premières versions ne disent pas leur réglage : c'était 24.
        let (mut place, mut icone) = (if titre.is_some() { 24 } else { 32 }, 16);
        if let Some([c, _, i]) = titre.and_then(regle) {
            (place, icone) = (c, i);
        }
        if taille > 0 || taille < 0 && titre.is_none() {
            icone = if taille > 0 { taille } else { ORIGINE };
        }
        Allure { icone: icone.clamp(MINI, MAXI), vide: (14 * (place.min(32) - 16)) as f32 / 16.0, annonce: format!("{}{}", titre.is_some(), titre.unwrap_or_default()) }.serree()
    }
    fn serree(mut self) -> Allure {
        self.vide = self.vide.max(4.0);
        self
    }
}
fn regle(titre: &str) -> Option<[i32; 3]> {
    let mut m = titre.strip_prefix("TC2 ")?.split(' ');
    let mut un = |fin: bool| {
        let mot = m.next()?;
        let n = mot.bytes().take_while(u8::is_ascii_digit).count();
        // Le dernier peut être suivi d'autre chose, mais pas d'une lettre.
        ((1..=3).contains(&n) && (n == mot.len() || fin && !mot[n..].starts_with(|c: char| c.is_alphanumeric() || c == '_'))).then(|| mot[..n].parse().ok()).flatten()
    };
    Some([un(false)?, un(false)?, un(true)?])
}

/// Ce qui tient dans la barre : le dessin, le pourcentage dessous, puis la jauge. Tout en pixels à 100 %.
struct Gabarit {
    icone: f32,
    chiffres: f32,
    epais: f32,
    logo: bool,
}
impl Gabarit {
    /// Quand la barre est trop basse, les chiffres rapetissent d'abord, puis la jauge, puis le dessin.
    fn neuf(icone: i32, hauteur: f32) -> Gabarit {
        // 12, comme l'heure.
        let mut g = Gabarit { icone: icone as f32, chiffres: (icone as f32 * 0.6).clamp(12.0, 16.0), epais: 3.0, logo: hauteur >= 32.0 };
        if !g.logo {
            g.chiffres = 12.0; // petite barre de Windows 10 : le pourcentage seul
            return g;
        }
        let place = hauteur - 1.0; // sous le trait du haut
        while g.haut() > place && g.chiffres > 10.0 {
            g.chiffres = (g.chiffres - 0.5).max(10.0);
        }
        if g.haut() > place {
            g.epais = 2.0;
        }
        while g.haut() > place && g.icone > 10.0 {
            g.icone -= 1.0;
        }
        g
    }
    /// Le bas du dessin touche presque les chiffres.
    fn haut(&self) -> f32 {
        (if self.logo { self.icone * 0.9 } else { 0.0 }) + self.chiffres * 1.375 + self.epais - 0.5
    }
    fn large(&self) -> f32 {
        (self.chiffres * 2.5).max(if self.logo { self.icone } else { 0.0 })
    }
}
fn rond(x: f64) -> i32 {
    x.round_ties_even() as i32
}
/// Largeur d'un logo. Plus serré quand les logos passent sur le dernier bouton : ils en cachent moins.
pub fn cellule(allure: &Allure, hauteur: i32, e: f32, dessus: bool) -> i32 {
    let vide = if dessus { allure.vide.min(8.0) } else { allure.vide };
    rond(((Gabarit::neuf(allure.icone, hauteur as f32 / e).large() + vide) * e) as f64)
}
pub fn fondu(e: f32, dessus: bool) -> i32 {
    if dessus { rond((14.0 * e) as f64) } else { 0 }
}

// -------------------------------------------------------------------------- Couleurs ------

pub type Couleur = (u8, u8, u8);
fn argb(a: i32, c: Couleur) -> u32 {
    (a as u32) << 24 | (c.0 as u32) << 16 | (c.1 as u32) << 8 | c.2 as u32
}
fn texte(clair: bool) -> Couleur {
    if clair { (26, 26, 26) } else { (255, 255, 255) }
}
fn bleu(clair: bool) -> Couleur {
    if clair { (0, 103, 192) } else { (0, 180, 255) }
}
/// Le dessin de l'appareil : bleu au-dessus de 50 %, et toujours bleu en charge.
fn teinte_dessin(b: &Batterie, clair: bool) -> Couleur {
    if b.en_charge() || b.pourcent > 50 { bleu(clair) } else { teinte(b, clair) }
}
/// La jauge : bleue au-dessus de 50 %, sinon comme le pourcentage.
fn teinte_jauge(b: &Batterie, clair: bool) -> Couleur {
    if !b.en_charge() && b.pourcent > 50 { bleu(clair) } else { teinte(b, clair) }
}
/// Le pourcentage : vert en charge, rouge sous 15 %, orange sous 30 %, jaune jusqu'à 50 %, sinon la couleur du texte de la barre. Les mêmes seuils que l'onglet Batteries.
fn teinte(b: &Batterie, clair: bool) -> Couleur {
    let (c, s) = match b.pourcent {
        _ if b.en_charge() => ((16, 124, 16), (108, 203, 95)),
        ..15 => ((196, 43, 28), (255, 98, 87)),
        ..30 => ((157, 93, 0), (255, 176, 58)),
        ..=50 => ((128, 106, 0), (255, 226, 60)),
        _ => return texte(clair),
    };
    if clair { c } else { s }
}

// ---------------------------------------------------------------------------- Formes ------

/// Le dessin de chaque type d'appareil, sur une grille de 24 : ce qui est tracé, puis ce qui est rempli.
/// Les mêmes que les « Trait-... » et « Plein-... » d'Interface.xaml. Les bords droits tombent sur des pixels entiers à 100 %.
const FORMES: [(&str, &str, &str); 5] = [
    ("souris", "M11.4,3 C14.9,3 17.4,5.6 17.4,9 L17.4,15 C17.4,18.4 14.9,21 11.4,21 C7.9,21 5.4,18.4 5.4,15 L5.4,9 C5.4,5.6 7.9,3 11.4,3 Z M11.4,6.6 L11.4,9.6", ""),
    (
        "clavier",
        "M4.2,6.6 L19.8,6.6 C21.13,6.6 22.2,7.67 22.2,9 L22.2,15 C22.2,16.33 21.13,17.4 19.8,17.4 L4.2,17.4 C2.87,17.4 1.8,16.33 1.8,15 L1.8,9 C1.8,7.67 2.87,6.6 4.2,6.6 Z M8.4,14.1 L15.6,14.1",
        "M5.4,9.3 L7.2,9.3 L7.2,11.1 L5.4,11.1 Z M9.3,9.3 L11.1,9.3 L11.1,11.1 L9.3,11.1 Z M12.9,9.3 L14.7,9.3 L14.7,11.1 L12.9,11.1 Z M16.8,9.3 L18.6,9.3 L18.6,11.1 L16.8,11.1 Z",
    ),
    (
        "casque",
        "M4.2,12.6 L4.2,11.4 C4.2,7 7.3,3.6 11.4,3.6 C15.5,3.6 18.6,7 18.6,11.4 L18.6,12.6 M18.6,19.2 C18.6,20.9 17.2,21.6 15.4,21.6 L12.6,21.6",
        "M4.2,12 L5.7,12 C6.7,12 7.5,12.8 7.5,13.8 L7.5,17.7 C7.5,18.7 6.7,19.5 5.7,19.5 L5.4,19.5 C3.9,19.5 2.7,18.3 2.7,16.8 L2.7,13.5 C2.7,12.7 3.4,12 4.2,12 Z M18.6,12 L17.1,12 C16.1,12 15.3,12.8 15.3,13.8 L15.3,17.7 C15.3,18.7 16.1,19.5 17.1,19.5 L17.4,19.5 C18.9,19.5 20.1,18.3 20.1,16.8 L20.1,13.5 C20.1,12.7 19.4,12 18.6,12 Z",
    ),
    (
        "manette",
        "M7.2,5.4 L16.8,5.4 C19.4,5.4 20.6,7 21.1,9.2 C21.7,11.7 22.2,14 22.2,15.9 C22.2,17.6 21.2,18.6 19.9,18.6 C18.6,18.6 17.9,17.8 17.1,16.8 C16.4,15.8 15.7,15 14.4,15 L9.6,15 C8.3,15 7.6,15.8 6.9,16.8 C6.1,17.8 5.4,18.6 4.1,18.6 C2.8,18.6 1.8,17.6 1.8,15.9 C1.8,14 2.3,11.7 2.9,9.2 C3.4,7 4.6,5.4 7.2,5.4 Z M7.8,8.4 L7.8,12 M6,10.2 L9.6,10.2",
        "M13.8,11.4 C13.8,10.74 14.34,10.2 15,10.2 C15.66,10.2 16.2,10.74 16.2,11.4 C16.2,12.06 15.66,12.6 15,12.6 C14.34,12.6 13.8,12.06 13.8,11.4 Z M16.2,9 C16.2,8.34 16.74,7.8 17.4,7.8 C18.06,7.8 18.6,8.34 18.6,9 C18.6,9.66 18.06,10.2 17.4,10.2 C16.74,10.2 16.2,9.66 16.2,9 Z",
    ),
    ("autre", "M4.2,7.8 L17.4,7.8 C18.73,7.8 19.8,8.87 19.8,10.2 L19.8,13.8 C19.8,15.13 18.73,16.2 17.4,16.2 L4.2,16.2 C2.87,16.2 1.8,15.13 1.8,13.8 L1.8,10.2 C1.8,8.87 2.87,7.8 4.2,7.8 Z M22.2,10.8 L22.2,13.2", "M4.8,10.2 L12,10.2 L12,13.8 L4.8,13.8 Z"),
];

// ----------------------------------------------------------------------------- GDI+ ------

/// Un objet de GDI+, rendu en sortant.
macro_rules! objet {
    ($nom:ident, $sorte:ty, $rendre:ident) => {
        struct $nom(*mut $sorte);
        impl Drop for $nom {
            fn drop(&mut self) {
                if !self.0.is_null() {
                    unsafe { $rendre(self.0 as *mut _) };
                }
            }
        }
    };
}
/// Le crée par une fonction dont la réponse arrive dans le dernier argument.
macro_rules! neuf {
    ($nom:ident, $f:ident($($x:expr),*)) => {{
        let mut o = std::ptr::null_mut();
        unsafe { $f($($x,)* &mut o) };
        $nom(o)
    }};
}
objet!(Feuille, GpGraphics, GdipDeleteGraphics);
objet!(Pinceau, GpSolidFill, GdipDeleteBrush);
objet!(Plume, GpPen, GdipDeletePen);
objet!(Chemin, GpPath, GdipDeletePath);
objet!(Famille, GpFontFamily, GdipDeleteFontFamily);
objet!(Police, GpFont, GdipDeleteFont);
objet!(Format, GpStringFormat, GdipDeleteStringFormat);
objet!(Sur, GpBitmap, GdipDisposeImage);

fn pinceau(couleur: u32) -> Pinceau {
    neuf!(Pinceau, GdipCreateSolidFill(couleur))
}
fn police(nom: &str, taille: f32) -> Police {
    let f = neuf!(Famille, GdipCreateFontFamilyFromName(p(&large(nom)), std::ptr::null_mut()));
    neuf!(Police, GdipCreateFont(f.0, taille, 0, UnitPixel))
}
/// Des pixels à nous : bleu, vert, rouge, opacité.
pub struct Image {
    pub largeur: i32,
    pub hauteur: i32,
    pub pixels: Vec<u32>,
}
const SIMPLE: i32 = 0x26200A;
const MULTIPLIE: i32 = 0xE200B;
impl Image {
    fn vide(largeur: i32, hauteur: i32) -> Image {
        Image { largeur, hauteur, pixels: vec![0; (largeur * hauteur) as usize] }
    }
    fn sur(&mut self, sorte: i32) -> Sur {
        neuf!(Sur, GdipCreateBitmapFromScan0(self.largeur, self.hauteur, self.largeur * 4, sorte, Some(self.pixels.as_mut_ptr() as *const u8)))
    }
}
fn feuille(sur: &Sur) -> Feuille {
    neuf!(Feuille, GdipGetImageGraphicsContext(sur.0 as *mut GpImage))
}
impl Feuille {
    fn rectangle(&self, couleur: u32, x: i32, y: i32, l: i32, h: i32) {
        unsafe { GdipFillRectangleI(self.0, pinceau(couleur).0 as *mut _, x, y, l, h) };
    }
    fn remplir(&self, couleur: u32, c: &Chemin) {
        unsafe { GdipFillPath(self.0, pinceau(couleur).0 as *mut _, c.0) };
    }
    /// La grille de 24 posée à cet endroit.
    fn grille(&self, x: i32, y: i32, taille: f32) {
        unsafe {
            GdipSetPixelOffsetMode(self.0, PixelOffsetModeHighQuality);
            GdipTranslateWorldTransform(self.0, x as f32, y as f32, MatrixOrderPrepend);
            GdipScaleWorldTransform(self.0, taille / 24.0, taille / 24.0, MatrixOrderPrepend);
        }
    }
    fn image(&self, sur: &Sur, x: i32, y: i32, cote: i32) {
        unsafe { GdipDrawImageRectI(self.0, sur.0 as *mut GpImage, x, y, cote, cote) };
    }
    fn ecrire(&self, mots: &str, police: &Police, couleur: u32, x: f32, y: f32) {
        // Centré sur ce point, sans rien couper.
        let modele = {
            let mut o = std::ptr::null_mut();
            unsafe { GdipStringFormatGetGenericTypographic(&mut o) };
            o // il est à GDI+
        };
        let f = neuf!(Format, GdipCloneStringFormat(modele));
        unsafe {
            GdipSetStringFormatAlign(f.0, StringAlignmentCenter);
            GdipSetStringFormatFlags(f.0, StringFormatFlagsNoWrap.0 | StringFormatFlagsNoClip.0);
            GdipDrawString(self.0, p(&large(mots)), -1, police.0, &RectF { X: x, Y: y, Width: 0.0, Height: 0.0 }, f.0, pinceau(couleur).0 as *const _);
        }
    }
    fn barreau(&self, couleur: u32, x: f32, y: f32, l: f32, h: f32) {
        let c = neuf!(Chemin, GdipCreatePath(FillModeAlternate));
        unsafe {
            GdipAddPathArc(c.0, x, y, h, h, 90.0, 180.0);
            GdipAddPathArc(c.0, x + l - h, y, h, h, 270.0, 180.0);
            GdipClosePathFigure(c.0);
        }
        self.remplir(couleur, &c);
    }
}
fn commencer() {
    static UNE: Once = Once::new();
    UNE.call_once(|| {
        let mut jeton = 0;
        unsafe { GdiplusStartup(&mut jeton, &GdiplusStartupInput { GdiplusVersion: 1, ..Default::default() }, std::ptr::null_mut()) };
    });
}
enum Partie {
    Trait,
    Plein,
    Interieur,
}
/// Lit un dessin écrit comme dans WPF, avec seulement M, L, C et Z.
fn tracer(genre: &str, partie: Partie) -> Chemin {
    let forme = FORMES.iter().find(|f| f.0 == genre).unwrap_or(&FORMES[4]);
    let interieur = matches!(partie, Partie::Interieur);
    let c = neuf!(Chemin, GdipCreatePath(if interieur { FillModeWinding } else { FillModeAlternate }));
    for figure in if matches!(partie, Partie::Plein) { forme.2 } else { forme.1 }.split('M').skip(1) {
        // Une ligne ouverte n'a pas d'intérieur.
        if interieur && !figure.contains('Z') {
            continue;
        }
        let mut ici = (0.0, 0.0);
        let figure = format!("M{figure}");
        let debuts: Vec<usize> = figure.char_indices().filter(|x| x.1.is_ascii_uppercase()).map(|x| x.0).collect();
        for (i, d) in debuts.iter().enumerate() {
            let suite = &figure[d + 1..debuts.get(i + 1).copied().unwrap_or(figure.len())];
            let n: Vec<f32> = suite.split([' ', ',']).filter_map(|x| x.parse().ok()).collect();
            let but = if let [.., x, y] = n[..] { (x, y) } else { ici };
            unsafe {
                match figure.as_bytes()[*d] {
                    b'M' => GdipStartPathFigure(c.0),
                    b'L' => GdipAddPathLine(c.0, ici.0, ici.1, but.0, but.1),
                    b'C' => GdipAddPathBezier(c.0, ici.0, ici.1, n[0], n[1], n[2], n[3], but.0, but.1),
                    _ => GdipClosePathFigure(c.0),
                }
            };
            ici = but;
        }
    }
    c
}

/// L'appareil en trait lumineux : le tracé, un voile à l'intérieur, et un halo autour. `x`, `y` : le coin du dessin ; `taille` : son côté, en pixels.
fn lueur(g: &Feuille, genre: &str, alpha: i32, teinte: Couleur, x: i32, y: i32, taille: f32, force: f32) {
    let e = taille / 20.0;
    let bord = (9.0 * e).ceil() as i32;
    let cote = taille.ceil() as i32 + 2 * bord;
    let couleur = argb(alpha, teinte);
    let mut net = Image::vide(cote, cote);
    {
        let sur = net.sur(SIMPLE);
        let d = feuille(&sur);
        let plume = neuf!(Plume, GdipCreatePen1(couleur, (30.0 / taille).max(1.65), UnitWorld));
        unsafe {
            GdipSetPenLineJoin(plume.0, LineJoinRound);
            GdipSetPenStartCap(plume.0, LineCapRound);
            GdipSetPenEndCap(plume.0, LineCapRound);
            GdipSetSmoothingMode(d.0, SmoothingModeAntiAlias);
        }
        d.grille(bord, bord, taille);
        unsafe { GdipDrawPath(d.0, plume.0, tracer(genre, Partie::Trait).0) };
        d.remplir(couleur, &tracer(genre, Partie::Plein));
    }
    for (rayon, force) in [((2.4 * e).ceil() as i32, force), (rond((1.2 * e) as f64), force * 0.8)] {
        let mut halo = flouter(&net, rayon.max(1), force);
        g.image(&halo.sur(SIMPLE), x - bord, y - bord, cote);
    }
    let mut etat = 0;
    unsafe { GdipSaveGraphics(g.0, &mut etat) };
    g.grille(x, y, taille);
    g.remplir(argb(alpha * 34 / 255, teinte), &tracer(genre, Partie::Interieur));
    unsafe { GdipRestoreGraphics(g.0, etat) };
    g.image(&net.sur(SIMPLE), x - bord, y - bord, cote);
}
/// Le même dessin, flou et plus ou moins fort. Trois moyennes de suite valent un vrai flou.
fn flouter(net: &Image, rayon: i32, force: f32) -> Image {
    let (l, h, r) = (net.largeur as usize, net.hauteur as usize, rayon as isize);
    let large = (2 * rayon + 1) as f32;
    let mut a: Vec<f32> = net.pixels.iter().map(|p| (p >> 24) as f32).collect();
    // La teinte : d'un point tout à fait opaque, sinon du premier bien visible.
    let mut teinte = 0;
    for (p, a) in net.pixels.iter().zip(&a) {
        if *a == 255.0 || teinte == 0 && *a > 100.0 {
            teinte = p & 0xFFFFFF;
        }
    }
    for passe in 0..6 {
        let en_ligne = passe % 2 == 0;
        let (lignes, points, pas, saut) = if en_ligne { (h, l, 1, l) } else { (l, h, l, 1) };
        let mut b = vec![0f32; a.len()];
        for j in 0..lignes {
            let mut somme = 0.0;
            for i in -r..points as isize {
                if i + r < points as isize {
                    somme += a[j * saut + (i + r) as usize * pas];
                }
                if i - r > 0 {
                    somme -= a[j * saut + (i - r - 1) as usize * pas];
                }
                if i >= 0 {
                    b[j * saut + i as usize * pas] = somme / large;
                }
            }
        }
        a = b;
    }
    Image { largeur: net.largeur, hauteur: net.hauteur, pixels: a.iter().map(|a| ((a * force).clamp(0.0, 255.0) as u32) << 24 | teinte).collect() }
}

/// `fond` : la couleur de la barre quand les logos passent sur un bouton, rien sinon. Il commence en fondu, pour que le bouton
/// s'efface au lieu d'être coupé net, et laisse voir le trait fin que Windows dessine en haut de la barre.
pub fn dessiner(batteries: &[Batterie], hauteur: i32, e: f32, clair: bool, fond: Option<Couleur>, allure: &Allure) -> Image {
    commencer();
    let gabarit = Gabarit::neuf(allure.icone, hauteur as f32 / e);
    let (l, debut, trait_) = (cellule(allure, hauteur, e, fond.is_some()), fondu(e, fond.is_some()), e.ceil() as i32);
    let mut image = Image::vide(debut + l * batteries.len() as i32, hauteur);
    let largeur = image.largeur;
    {
        let sur = image.sur(MULTIPLIE);
        let g = feuille(&sur);
        unsafe { GdipSetClipRectI(g.0, 0, trait_, largeur, hauteur - trait_, CombineModeReplace) }; // même le halo ne passe pas sur le trait du haut
        if let Some(c) = fond {
            g.rectangle(argb(255, c), debut, trait_, largeur - debut, hauteur - trait_);
            for x in 0..debut {
                g.rectangle(argb(255 * (x + 1) / (debut + 1), c), x, trait_, 1, hauteur - trait_);
            }
        }
        for (i, b) in batteries.iter().enumerate() {
            un(&g, b, debut + i as i32 * l, l, hauteur, e, clair, trait_, &gabarit);
        }
    }
    image
}
#[allow(clippy::too_many_arguments)]
fn un(g: &Feuille, b: &Batterie, x: i32, l: i32, h: i32, e: f32, clair: bool, trait_: i32, t: &Gabarit) {
    let force = if b.veille() { 120 } else { 255 }; // pâle : appareil en veille, dernière mesure
    unsafe { GdipSetTextRenderingHint(g.0, TextRenderingHintAntiAliasGridFit) };
    g.rectangle(argb(1, texte(clair)), x, trait_, l, h - trait_); // presque invisible, mais cliquable
    unsafe { GdipSetSmoothingMode(g.0, SmoothingModeAntiAlias) };
    let (cote, mut haut, milieu) = (t.icone * e, (h as f32 - t.haut() * e) / 2.0, x as f32 + l as f32 / 2.0);
    let couleur = argb(force, teinte(b, clair));
    if t.logo {
        let coin = (rond((milieu - cote * if b.en_charge() { 0.75 } else { 0.5 }) as f64), rond((haut - cote * 0.075).max(trait_ as f32) as f64));
        lueur(g, &b.genre, force, teinte_dessin(b, clair), coin.0, coin.1, cote, if clair { 0.7 } else { 1.5 });
        if b.en_charge() {
            // Pleine, ou en charge.
            let petites = police("Segoe MDL2 Assets", (8.0 * e).max(cote * 0.45));
            g.ecrire(if b.pourcent >= 100 { "\u{E73E}" } else { "\u{E945}" }, &petites, couleur, milieu + cote * 0.55, haut + cote * 0.2);
        }
        haut += cote * 0.9;
    }
    g.ecrire(&format!("{}%", b.pourcent), &police("Segoe UI", t.chiffres * e), couleur, milieu, haut);
    let (jauge, y, epais) = (t.chiffres * 2.5 * e, haut + t.chiffres * 1.375 * e, t.epais.max(rond((t.epais * e) as f64) as f32));
    g.barreau(argb(if b.veille() { 35 } else { 70 }, texte(clair)), milieu - jauge / 2.0, y, jauge, epais);
    g.barreau(argb(force, teinte_jauge(b, clair)), milieu - jauge / 2.0, y, epais.max(jauge * b.pourcent.min(100) as f32 / 100.0), epais);
}

#[cfg(test)]
pub mod essais {
    use super::*;
    use crate::base::maintenant;
    pub fn batterie(genre: &str, pourcent: i32, charge: bool, age: i64) -> Batterie {
        Batterie { nom: "x".into(), genre: genre.into(), source: "Opti Monor", pourcent, charge, mesure: maintenant() - age * 60_000 - 1000, ..Default::default() }
    }
    fn normale() -> Allure {
        Allure::calculer(None, -1)
    }
    impl Image {
        /// Rouge, vert, bleu, opacité, sans la multiplication.
        fn point(&self, x: i32, y: i32) -> (i32, i32, i32, i32) {
            let p = self.pixels[(y * self.largeur + x) as usize];
            let a = (p >> 24) as i32;
            let c = |n: u32| if a == 0 { 0 } else { (p >> n & 255) as i32 * 255 / a };
            (c(16), c(8), c(0), a)
        }
    }
    #[test]
    fn couleurs() {
        for (clair, rouge, orange, jaune, vert) in [(false, (255, 98, 87), (255, 176, 58), (255, 226, 60), (108, 203, 95)), (true, (196, 43, 28), (157, 93, 0), (128, 106, 0), (16, 124, 16))] {
            let c = |p, charge, age| teinte(&batterie("souris", p, charge, age), clair);
            assert_eq!([0, 14, 15, 29, 30, 50, 51, 100].map(|p| c(p, false, 0)), [rouge, rouge, orange, orange, jaune, jaune, texte(clair), texte(clair)]);
            assert_eq!([c(10, true, 0), c(10, true, 30)], [vert, rouge]);
            let deux = |p, charge, age| {
                let b = batterie("souris", p, charge, age);
                (teinte_dessin(&b, clair) == bleu(clair), teinte_jauge(&b, clair) == bleu(clair))
            };
            assert_eq!([deux(100, false, 0), deux(51, false, 0), deux(50, false, 0), deux(98, true, 0), deux(8, true, 0), deux(8, true, 30)], [(true, true), (true, true), (false, false), (true, false), (true, false), (false, false)]);
        }
    }
    #[test]
    fn memes_dessins_que_l_application() {
        let xaml = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..\\..\\Application\\Interface.xaml")).unwrap();
        for (nom, t, plein) in FORMES {
            assert!(xaml.contains(&format!("<Geometry x:Key=\"Trait-{nom}\">{t}</Geometry>")), "{nom}");
            assert!(plein.is_empty() || xaml.contains(&format!("<Geometry x:Key=\"Plein-{nom}\">{plein}</Geometry>")), "{nom}");
        }
    }
    #[test]
    fn allures() {
        let a = |t: Option<&str>, n| {
            let a = Allure::calculer(t, n);
            (a.icone, a.vide)
        };
        assert_eq!([a(None, 0), a(Some(""), 0), a(Some("TC2 24 48 20 1"), 0), a(Some("TC2 x"), 0)], [(16, 14.0), (16, 7.0), (20, 7.0), (16, 7.0)]);
        assert_eq!([a(None, -1), a(Some(""), -1), a(Some("TC2 24 48 18 0"), -1)], [(20, 14.0), (16, 7.0), (18, 7.0)]);
        assert_eq!([a(None, 24), a(Some("TC2 32 48 16 0"), 24), a(None, 5), a(None, 90), a(Some("TC2 18 48 16 0"), 0)], [(24, 14.0), (24, 14.0), (14, 14.0), (32, 14.0), (16, 4.0)]);
    }
    #[test]
    fn tout_tient() {
        for h in 32..=64 {
            for i in 14..=32 {
                let g = Gabarit::neuf(i, h as f32);
                assert!(g.logo && g.haut() <= h as f32 - 1.0 && g.chiffres >= 10.0 && g.icone <= i as f32, "{i} dans {h}");
            }
        }
        assert!(!Gabarit::neuf(20, 30.0).logo);
    }
    #[test]
    fn cote_a_cote() {
        let trois = [batterie("souris", 92, false, 0), batterie("casque", 98, true, 0), batterie("manette", 9, false, 0)];
        for e in [1.0f32, 1.5, 2.0] {
            let h = (48.0 * e) as i32;
            let i = dessiner(&trois, h, e, false, None, &normale());
            let l = (44.0 * e) as i32;
            assert_eq!((i.largeur, i.hauteur), (3 * l, h));
            let vus = [0, 1, 2].map(|n| {
                let mut c = [0; 4];
                for x in n * l..(n + 1) * l {
                    for y in 0..h {
                        let (r, v, b, a) = i.point(x, y);
                        if a >= 200 {
                            if b > r + 90 && b > v + 40 { c[0] += 1 } else if v > r + 60 { c[1] += 1 } else if r > v + 60 { c[2] += 1 } else if r > 200 { c[3] += 1 }
                        }
                    }
                }
                c.map(|c| c > 8)
            });
            assert_eq!(vus, [[true, false, false, true], [true, true, false, false], [false, false, true, false]], "bleu, vert, rouge, blanc à {e}");
            // Sur un bouton : un fond de la couleur de la barre, qui commence en fondu et laisse voir le trait du haut de la barre.
            let i = dessiner(&trois, h, e, false, Some((28, 28, 28)), &normale());
            let (d, t) = ((14.0 * e) as i32, e.ceil() as i32);
            assert_eq!(i.largeur, d + 3 * (38.0 * e) as i32);
            assert!((0..i.largeur).all(|x| i.point(x, 0).3 == 0), "rien ne dépasse sur le trait");
            assert!(i.point(0, h - 1).3 < 30 && (1..d).all(|x| i.point(x, h - 1).3 > i.point(x - 1, h - 1).3));
            assert!((i.point(d, h - 1).0 - 28).abs() <= 1 && i.point(i.largeur - 1, t).3 == 255);
        }
        assert_eq!(dessiner(&trois, 30, 1.0, false, None, &normale()).hauteur, 30);
    }
    #[test]
    fn halo_et_taille() {
        let une = [batterie("souris", 92, false, 0)];
        let i = dessiner(&une, 48, 1.0, false, None, &normale());
        let halo = (0..44).flat_map(|x| (1..26).map(move |y| (x, y))).filter(|(x, y)| matches!(i.point(*x, *y), (r, _, b, 16..130) if b > 180 && r < 40)).count();
        assert!(halo > 80 && i.point(2, 12).3 <= 2 && i.point(42, 12).3 <= 2, "un halo bleu autour du dessin, pas jusqu'au bord");
        // Le dessin grandit avec la taille.
        let cotes = [14, 16, 20, 24, 32].map(|t| {
            let i = dessiner(&une, 64, 1.0, false, None, &Allure::calculer(None, t));
            let lignes: Vec<i32> = (0..64).filter(|y| (0..i.largeur).any(|x| matches!(i.point(x, *y), (r, _, b, a) if a > 160 && b > 180 && r < 60))).collect();
            let fin = lignes.windows(2).position(|w| w[1] > w[0] + 2).unwrap_or(lignes.len() - 1);
            lignes[fin] - lignes[0] + 1
        });
        assert!(cotes.windows(2).all(|w| w[0] < w[1]), "{cotes:?}");
    }
    /// Pour comparer avec le programme d'avant, au point près : écrit chaque dessin dans le dossier donné.
    #[test]
    #[ignore]
    fn comparer() {
        let dossier = std::path::PathBuf::from(std::env::var("OPTI_ESSAI_DOSSIER").unwrap());
        for (n, (b, h, e, clair, fond, titre, taille)) in cas().into_iter().enumerate() {
            let i = dessiner(&b, h, e, clair, fond, &Allure::calculer(titre, taille));
            let mut o: Vec<u8> = [i.largeur, i.hauteur].iter().flat_map(|x| x.to_le_bytes()).collect();
            o.extend(i.pixels.iter().flat_map(|p| p.to_le_bytes()));
            std::fs::write(dossier.join(format!("{n}.rust")), o).unwrap();
        }
    }
    type Cas = (Vec<Batterie>, i32, f32, bool, Option<Couleur>, Option<&'static str>, i32);
    fn cas() -> Vec<Cas> {
        let toutes = || vec![batterie("souris", 92, false, 0), batterie("clavier", 100, true, 0), batterie("casque", 45, true, 0), batterie("manette", 9, false, 0), batterie("autre", 28, false, 0), batterie("souris", 63, false, 60), batterie("casque", 0, false, 0)];
        let mut v = vec![];
        for clair in [false, true] {
            for (h, e) in [(48, 1.0), (60, 1.25), (72, 1.5), (96, 2.0), (30, 1.0), (40, 1.0), (32, 1.0), (72, 1.0)] {
                for fond in [None, Some(if clair { (238, 238, 238) } else { (28, 28, 28) })] {
                    for (titre, taille) in [(None, -1), (None, 32), (Some("TC2 24 48 16 1"), 0), (None, 14)] {
                        v.push((toutes(), h, e, clair, fond, titre, taille));
                    }
                }
            }
        }
        v
    }
}
