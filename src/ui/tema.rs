//! Temas do Cascata. Cada tema é uma paleta; o visual do egui é montado a
//! partir dela.

use egui::{Color32, CornerRadius, FontFamily, FontId, Stroke, TextStyle, Visuals};

#[derive(Clone, Copy)]
pub struct Paleta {
    pub nome: &'static str,
    pub escuro: bool,
    pub fundo: Color32,
    pub painel: Color32,
    pub cartao: Color32,
    pub cartao_alto: Color32,
    pub borda: Color32,
    pub texto: Color32,
    pub fraco: Color32,
    pub acento: Color32,
    pub acento2: Color32,
    pub sobre_acento: Color32,
    pub ok: Color32,
    pub aviso: Color32,
    pub erro: Color32,
    /// Cores para as séries (produtos) nos gráficos.
    pub series: [Color32; 6],
}

const fn c(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

pub const TEMAS: [Paleta; 6] = [
    Paleta {
        nome: "Cascata",
        escuro: true,
        fundo: c(0x0B1416),
        painel: c(0x0F1C1F),
        cartao: c(0x132529),
        cartao_alto: c(0x193036),
        borda: c(0x22403F),
        texto: c(0xE4F1EF),
        fraco: c(0x86A3A0),
        acento: c(0x2DD4BF),
        acento2: c(0x38BDF8),
        sobre_acento: c(0x04211D),
        ok: c(0x4ADE80),
        aviso: c(0xFBBF24),
        erro: c(0xF87171),
        series: [c(0x2DD4BF), c(0x38BDF8), c(0xA78BFA), c(0xF472B6), c(0xFBBF24), c(0x4ADE80)],
    },
    Paleta {
        nome: "Claro",
        escuro: false,
        fundo: c(0xF3F6F8),
        painel: c(0xFFFFFF),
        cartao: c(0xFFFFFF),
        cartao_alto: c(0xEEF4F6),
        borda: c(0xD9E2E7),
        texto: c(0x14232B),
        fraco: c(0x5E707A),
        acento: c(0x0E7490),
        acento2: c(0x7C3AED),
        sobre_acento: c(0xFFFFFF),
        ok: c(0x15803D),
        aviso: c(0xB45309),
        erro: c(0xDC2626),
        series: [c(0x0E7490), c(0x7C3AED), c(0xDB2777), c(0xEA580C), c(0x15803D), c(0x2563EB)],
    },
    Paleta {
        nome: "Meia-noite",
        escuro: true,
        fundo: c(0x0C0E1A),
        painel: c(0x11142A),
        cartao: c(0x171B36),
        cartao_alto: c(0x1F2446),
        borda: c(0x2B3160),
        texto: c(0xE6E8FF),
        fraco: c(0x8D92C2),
        acento: c(0x818CF8),
        acento2: c(0xC084FC),
        sobre_acento: c(0x0C0E1A),
        ok: c(0x34D399),
        aviso: c(0xFCD34D),
        erro: c(0xFB7185),
        series: [c(0x818CF8), c(0xC084FC), c(0xF472B6), c(0x22D3EE), c(0xFCD34D), c(0x34D399)],
    },
    Paleta {
        nome: "Floresta",
        escuro: true,
        fundo: c(0x0E140E),
        painel: c(0x131B12),
        cartao: c(0x182318),
        cartao_alto: c(0x1F2D1E),
        borda: c(0x2E432C),
        texto: c(0xE7F0E2),
        fraco: c(0x93A88C),
        acento: c(0x86EFAC),
        acento2: c(0xD9F99D),
        sobre_acento: c(0x0E1A0F),
        ok: c(0x86EFAC),
        aviso: c(0xFDE68A),
        erro: c(0xFCA5A5),
        series: [c(0x86EFAC), c(0xD9F99D), c(0x67E8F9), c(0xFDBA74), c(0xF9A8D4), c(0xC4B5FD)],
    },
    Paleta {
        nome: "Areia",
        escuro: false,
        fundo: c(0xF6F1E7),
        painel: c(0xFBF7EF),
        cartao: c(0xFFFDF8),
        cartao_alto: c(0xF1E8D6),
        borda: c(0xE2D5BC),
        texto: c(0x2E2418),
        fraco: c(0x7A6A55),
        acento: c(0xB45309),
        acento2: c(0x0F766E),
        sobre_acento: c(0xFFFFFF),
        ok: c(0x3F7D20),
        aviso: c(0xA16207),
        erro: c(0xB91C1C),
        series: [c(0xB45309), c(0x0F766E), c(0x9D174D), c(0x4338CA), c(0x3F7D20), c(0x0369A1)],
    },
    Paleta {
        nome: "Neon",
        escuro: true,
        fundo: c(0x0D0612),
        painel: c(0x140A1C),
        cartao: c(0x1B0F26),
        cartao_alto: c(0x261536),
        borda: c(0x3D2152),
        texto: c(0xF8E8FF),
        fraco: c(0xA98BBE),
        acento: c(0xF0ABFC),
        acento2: c(0x67E8F9),
        sobre_acento: c(0x1A0322),
        ok: c(0x6EE7B7),
        aviso: c(0xFDE047),
        erro: c(0xFB7185),
        series: [c(0xF0ABFC), c(0x67E8F9), c(0xFDE047), c(0x6EE7B7), c(0xFB923C), c(0xA5B4FC)],
    },
];

pub fn paleta(i: usize) -> Paleta {
    TEMAS[i.min(TEMAS.len() - 1)]
}

pub fn aplicar(ctx: &egui::Context, p: &Paleta) {
    let mut v = if p.escuro { Visuals::dark() } else { Visuals::light() };
    v.panel_fill = p.fundo;
    v.window_fill = p.cartao;
    v.window_stroke = Stroke::new(1.0, p.borda);
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(10);
    v.extreme_bg_color = if p.escuro { p.painel } else { p.cartao_alto };
    v.faint_bg_color = p.cartao_alto;
    v.override_text_color = Some(p.texto);
    v.hyperlink_color = p.acento;
    v.warn_fg_color = p.aviso;
    v.error_fg_color = p.erro;
    v.selection.bg_fill = p.acento.linear_multiply(0.35);
    v.selection.stroke = Stroke::new(1.0, p.acento);

    let r = CornerRadius::same(8);
    v.widgets.noninteractive.bg_fill = p.cartao;
    v.widgets.noninteractive.weak_bg_fill = p.cartao;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.borda);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.texto);
    v.widgets.noninteractive.corner_radius = r;

    v.widgets.inactive.bg_fill = p.cartao_alto;
    v.widgets.inactive.weak_bg_fill = p.cartao_alto;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.borda);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.texto);
    v.widgets.inactive.corner_radius = r;

    v.widgets.hovered.bg_fill = mistura(p.cartao_alto, p.acento, 0.18);
    v.widgets.hovered.weak_bg_fill = mistura(p.cartao_alto, p.acento, 0.18);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.acento);
    v.widgets.hovered.fg_stroke = Stroke::new(1.5, p.texto);
    v.widgets.hovered.corner_radius = r;

    v.widgets.active.bg_fill = mistura(p.cartao_alto, p.acento, 0.35);
    v.widgets.active.weak_bg_fill = mistura(p.cartao_alto, p.acento, 0.35);
    v.widgets.active.bg_stroke = Stroke::new(1.0, p.acento);
    v.widgets.active.fg_stroke = Stroke::new(1.5, p.texto);
    v.widgets.active.corner_radius = r;

    v.widgets.open = v.widgets.active;
    let tema = if p.escuro { egui::Theme::Dark } else { egui::Theme::Light };
    ctx.set_theme(tema);
    ctx.set_visuals_of(tema, v);

    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
        s.spacing.interact_size.y = 30.0;
        s.text_styles = [
            (TextStyle::Heading, FontId::new(24.0, FontFamily::Proportional)),
            (TextStyle::Body, FontId::new(14.5, FontFamily::Proportional)),
            (TextStyle::Button, FontId::new(14.5, FontFamily::Proportional)),
            (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
            (TextStyle::Monospace, FontId::new(13.5, FontFamily::Monospace)),
        ]
        .into();
    });
}

pub fn mistura(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}
