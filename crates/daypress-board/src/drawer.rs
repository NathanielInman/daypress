//! GTK4 Layer-Shell drawer UI for `daypress`: Today, Calendar, and Catalog.

use crate::anim::{Motion, Spring};
use crate::icons;
use crate::linux::{find_monitor, load_config};
use crate::runner::Runner;
use crate::stage::Stage;
use async_channel::Sender;
use bar_anchor::Anchor;
use bar_anchor::outside::Outside;
use chrono::{Datelike, Local, NaiveDate};
use daypress_core::almanac::{Almanac, Category, Plate, month_theme};
use daypress_core::config::Config;
use daypress_core::lamp::{LEAF, Loaded};
use daypress_core::oklch::ThemePreset;
use daypress_core::paths;
use daypress_core::render::{self, options_from_config};
use daypress_core::state::{State, mm_dd_key};
use gtk::prelude::*;
use gtk::{gdk, glib};
use gtk4_layer_shell::{Edge as LsEdge, Layer, LayerShell};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime};

const DRAWER_MAX_HEIGHT: f64 = 0.80;
const DRAWER_GAP: f64 = 8.0;
/// How long a first `f` waits for the second that confirms it.
const CONFIRM: Duration = Duration::from_secs(4);
/// Plates on one catalog page.
const PAGE: usize = 16;
/// Previews kept; enough for the whole catalog in one theme.
const TEXTURES_KEPT: usize = 128;
const THEMES: [(&str, &str); 6] = [
    ("nord", "Nord"),
    ("nord0", "Nord 0"),
    ("gruvbox", "Gruvbox"),
    ("catppuccin", "Mocha"),
    ("warm-paper", "Paper"),
    ("raw", "Raw"),
];

pub enum Msg {
    OtherDrawerOpened,
    Control {
        cmd: String,
        anchor: Option<Anchor>,
    },
    Refresh,
    Restyle,
    /// A `daypress` command finished, with what went wrong if it failed.
    CommandDone(Option<String>),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Today,
    Calendar,
    Catalog,
}

impl Tab {
    const ALL: [Tab; 3] = [Tab::Today, Tab::Calendar, Tab::Catalog];
    fn label(self) -> &'static str {
        match self {
            Tab::Today => "Today",
            Tab::Calendar => "Calendar",
            Tab::Catalog => "Catalog",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum CatFilter {
    All,
    Category(Category),
    Flagged,
}

impl CatFilter {
    fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Category(c) => c.label(),
            Self::Flagged => "Flagged",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct PreviewKey {
    plate_id: String,
    theme: String,
    show_card: bool,
    width: u32,
    /// What else shapes the pixels: the config's look and the plate's files.
    look: (u64, bool, Option<String>),
    files: (Option<SystemTime>, Option<SystemTime>),
}

fn mtime(path: &std::path::Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok().and_then(|m| m.modified().ok())
}

pub struct Drawer {
    pub window: gtk::ApplicationWindow,
    /// Closes the drawer on an outside press, which still lands. Only a
    /// layer surface has one.
    outside: Option<Rc<Outside>>,
    runner: Runner,
    stage: Stage,
    spring: Spring,
    visible: Cell<bool>,
    cfg: RefCell<Config>,
    tab: Cell<Tab>,
    tabs: Vec<(Tab, gtk::Button)>,
    lamp: gtk::Label,
    sub: gtk::Label,
    chip: gtk::Label,
    notice: gtk::Label,
    content: gtk::Box,
    selected_month: Cell<u32>,
    selected_day: Cell<Option<(u32, u32)>>,
    filter: Cell<CatFilter>,
    page: Cell<usize>,
    /// The plate the first `f` named, and when.
    flag_armed: RefCell<Option<(String, Instant)>>,
    /// The shortcut still held down, so its repeats don't run it again.
    held_key: Cell<Option<gdk::Key>>,
    notice_timer: RefCell<Option<glib::SourceId>>,
    textures: RefCell<HashMap<PreviewKey, gdk::MemoryTexture>>,
    shooting: Cell<bool>,
}

fn label(text: &str, classes: &[&str]) -> gtk::Label {
    let l = gtk::Label::new(Some(text));
    l.set_xalign(0.0);
    for c in classes {
        l.add_css_class(c);
    }
    l
}

fn wrapped(text: &str, classes: &[&str]) -> gtk::Label {
    let l = label(text, classes);
    l.set_wrap(true);
    l.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    l
}

fn error_card(title: &str, detail: &str) -> gtk::Box {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 4);
    card.add_css_class("card");
    card.add_css_class("bad");
    card.append(&label(title, &["key-tag"]));
    card.append(&wrapped(detail, &["species-meta"]));
    card
}

/// Text that may be cut short with an ellipsis rather than widen the drawer.
fn ellipsized(text: &str, classes: &[&str]) -> gtk::Label {
    let l = label(text, classes);
    l.set_ellipsize(gtk::pango::EllipsizeMode::End);
    l
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let next_m = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
    let start = NaiveDate::from_ymd_opt(year, month, 1).unwrap_or_default();
    let end = NaiveDate::from_ymd_opt(next_m.0, next_m.1, 1).unwrap_or(start);
    (end - start).num_days().max(28) as u32
}

fn resolve_active_plate<'a>(
    almanac: &'a Almanac,
    state: &State,
    cfg: &Config,
    today: NaiveDate,
) -> Option<&'a Plate> {
    // What is on the desktop, flagged or not: the buttons act on it.
    if let Some(p) = state.current_plate.as_deref().and_then(|id| almanac.get(id)) {
        return Some(p);
    }
    state.resolve_plate(almanac, today, cfg.cycle).map(|c| c.plate)
}

impl Drawer {
    pub fn new(app: &gtk::Application, tx: Sender<Msg>, layer: bool) -> Rc<Self> {
        let cfg = load_config();
        let window = gtk::ApplicationWindow::new(app);
        window.add_css_class("daypress");
        window.set_decorated(false);
        window.set_title(Some("Daypress"));
        if layer {
            window.init_layer_shell();
            window.set_layer(Layer::Overlay);
            window.set_namespace(Some("daypress"));
            for e in [LsEdge::Top, LsEdge::Bottom, LsEdge::Left, LsEdge::Right] {
                window.set_anchor(e, true);
            }
            window.set_exclusive_zone(0);
        }

        let lamp = label(LEAF, &["lamp"]);
        lamp.set_valign(gtk::Align::Center);
        let brand = label("DAYPRESS", &["brand"]);
        let sub = label("Daily botanical plates", &["sub"]);
        sub.set_ellipsize(gtk::pango::EllipsizeMode::End);
        let who = gtk::Box::new(gtk::Orientation::Vertical, 0);
        who.set_hexpand(true);
        who.append(&brand);
        who.append(&sub);
        let chip = label("armed", &["chip"]);
        chip.set_valign(gtk::Align::Center);

        let header = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        header.append(&lamp);
        header.append(&who);
        header.append(&chip);

        let notice = wrapped("", &["notice"]);
        notice.set_visible(false);

        let tabrow = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        tabrow.add_css_class("tabs");
        tabrow.set_homogeneous(true);
        let tabs: Vec<(Tab, gtk::Button)> = Tab::ALL
            .iter()
            .map(|t| {
                let b = gtk::Button::with_label(t.label());
                b.set_focus_on_click(false);
                tabrow.append(&b);
                (*t, b)
            })
            .collect();

        let content = gtk::Box::new(gtk::Orientation::Vertical, 10);
        let scroll = gtk::ScrolledWindow::new();
        scroll.set_hscrollbar_policy(gtk::PolicyType::Never);
        scroll.set_propagate_natural_height(true);
        scroll.set_child(Some(&content));

        let foot = label(
            "1-3 tabs \u{b7} n next \u{b7} p pin \u{b7} f flag \u{b7} c card \u{b7} Esc",
            &["foot"],
        );

        let panel = gtk::Box::new(gtk::Orientation::Vertical, 10);
        panel.add_css_class("panel");
        panel.append(&header);
        panel.append(&notice);
        panel.append(&tabrow);
        panel.append(&scroll);
        panel.append(&foot);

        let width = cfg.bar.drawer_width.max(404) as f64;
        let spring = Spring::new(&panel, Motion::PANEL);
        let stage = Stage::new(&spring, width, DRAWER_MAX_HEIGHT, DRAWER_GAP);
        window.set_child(Some(&stage));

        let today = Local::now().date_naive();
        let outside = layer.then(|| Outside::new(&window, "daypress"));
        let d = Rc::new(Self {
            window,
            outside,
            runner: Runner::new(tx),
            stage,
            spring,
            visible: Cell::new(false),
            cfg: RefCell::new(cfg),
            tab: Cell::new(Tab::Today),
            tabs,
            lamp,
            sub,
            chip,
            notice,
            content,
            selected_month: Cell::new(today.month()),
            selected_day: Cell::new(Some((today.month(), today.day()))),
            filter: Cell::new(CatFilter::All),
            page: Cell::new(0),
            flag_armed: RefCell::new(None),
            held_key: Cell::new(None),
            notice_timer: RefCell::new(None),
            textures: RefCell::new(HashMap::new()),
            shooting: Cell::new(false),
        });
        d.connect();
        d
    }

    fn connect(self: &Rc<Self>) {
        let w = Rc::downgrade(self);
        self.stage.connect_outside(move || {
            if let Some(d) = w.upgrade() {
                d.hide();
            }
        });
        if let Some(outside) = &self.outside {
            let w = Rc::downgrade(self);
            outside.connect(move || {
                if let Some(d) = w.upgrade() {
                    d.hide();
                }
            });
        }
        let w = Rc::downgrade(self);
        self.stage.connect_placed(move |(x, y)| {
            if let Some(d) = w.upgrade() {
                d.spring.set_origin(x, y);
                if let Some(o) = &d.outside {
                    o.placed(d.stage.rect());
                }
            }
        });

        for (tab, b) in &self.tabs {
            let w = Rc::downgrade(self);
            let tab = *tab;
            b.connect_clicked(move |_| {
                if let Some(d) = w.upgrade() {
                    d.set_tab(tab);
                }
            });
        }

        let keys = gtk::EventControllerKey::new();
        let w = Rc::downgrade(self);
        keys.connect_key_pressed(move |_, key, _, mods| {
            let Some(d) = w.upgrade() else { return glib::Propagation::Proceed };
            let chord = gdk::ModifierType::CONTROL_MASK
                | gdk::ModifierType::ALT_MASK
                | gdk::ModifierType::SUPER_MASK
                | gdk::ModifierType::META_MASK
                | gdk::ModifierType::HYPER_MASK;
            if mods.intersects(chord) {
                return glib::Propagation::Proceed;
            }
            let repeat = d.held_key.replace(Some(key)) == Some(key);
            if repeat && matches!(key, gdk::Key::n | gdk::Key::p | gdk::Key::f | gdk::Key::c) {
                return glib::Propagation::Stop;
            }
            d.on_key(key)
        });
        let w = Rc::downgrade(self);
        keys.connect_key_released(move |_, _, _, _| {
            if let Some(d) = w.upgrade() {
                d.held_key.set(None);
            }
        });
        self.window.add_controller(keys);
    }

    fn on_key(self: &Rc<Self>, key: gdk::Key) -> glib::Propagation {
        match key {
            gdk::Key::Escape => self.hide(),
            gdk::Key::_1 => self.set_tab(Tab::Today),
            gdk::Key::_2 => self.set_tab(Tab::Calendar),
            gdk::Key::_3 => self.set_tab(Tab::Catalog),
            gdk::Key::n | gdk::Key::p | gdk::Key::f | gdk::Key::c if self.runner.busy() => {}
            gdk::Key::n => self.send_cli(["next"]),
            gdk::Key::p => self.send_cli(["pin"]),
            gdk::Key::f => self.flag_by_key(),
            gdk::Key::c => self.toggle_card(),
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    }

    fn send_cli<I, S>(self: &Rc<Self>, args: I)
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        if self.shooting.get() {
            return;
        }
        self.runner.send(args.into_iter().map(Into::into).collect());
    }

    /// Flagging swaps the wallpaper and takes the plate out of rotation, so the
    /// key asks for itself twice.
    fn flag_by_key(self: &Rc<Self>) {
        let loaded = Loaded::read();
        let today = Local::now().date_naive();
        let Some(plate) = loaded
            .almanac
            .as_ref()
            .and_then(|a| resolve_active_plate(a, &loaded.state, &loaded.cfg, today))
        else {
            return;
        };
        if loaded.state.is_flagged(&plate.id) {
            self.show_notice(&format!("{} is already flagged", plate.latin), false);
            return;
        }
        let armed = self.flag_armed.borrow_mut().take();
        if armed.is_some_and(|(id, at)| id == plate.id && at.elapsed() < CONFIRM) {
            self.show_notice("", false);
            self.send_cli(["ban", &plate.id, "--reason", "flagged via board"]);
        } else {
            *self.flag_armed.borrow_mut() = Some((plate.id.clone(), Instant::now()));
            self.show_notice(&format!("Press f again to flag {}", plate.latin), false);
        }
    }

    fn toggle_card(self: &Rc<Self>) {
        let cfg = self.cfg.borrow().clone();
        let st = State::load(&paths::state_file()).unwrap_or_default();
        let cur = st.show_card_override.unwrap_or(cfg.show_card);
        self.send_cli(["card", if cur { "off" } else { "on" }]);
    }

    pub fn handle(self: &Rc<Self>, msg: Msg) {
        match msg {
            Msg::OtherDrawerOpened => self.hide(),
            Msg::Control { cmd, anchor } => match cmd.as_str() {
                "toggle" => {
                    if self.visible.get() {
                        self.hide();
                    } else if !self.swallow_toggle() {
                        self.open(anchor);
                    }
                }
                "show" => self.open(anchor),
                "hide" => self.hide(),
                _ => self.open(anchor),
            },
            Msg::Refresh => self.refresh(),
            Msg::Restyle => {
                let cfg = load_config();
                crate::theme::apply(&cfg);
                self.refresh();
            }
            Msg::CommandDone(failure) => {
                self.runner.done();
                if let Some(text) = failure {
                    self.show_notice(&text, true);
                }
                self.refresh();
            }
        }
    }

    fn refresh(self: &Rc<Self>) {
        *self.cfg.borrow_mut() = load_config();
        if self.visible.get() {
            self.render();
        }
    }

    fn show_notice(self: &Rc<Self>, text: &str, is_bad: bool) {
        if let Some(src) = self.notice_timer.borrow_mut().take() {
            src.remove();
        }
        self.notice.set_text(text);
        if is_bad {
            self.notice.add_css_class("bad");
        } else {
            self.notice.remove_css_class("bad");
        }
        self.notice.set_visible(!text.is_empty());
        let w = Rc::downgrade(self);
        let id = glib::timeout_add_local_once(CONFIRM, move || {
            if let Some(d) = w.upgrade() {
                // A timer that has fired must not be removed again.
                d.notice_timer.borrow_mut().take();
                d.notice.set_visible(false);
            }
        });
        *self.notice_timer.borrow_mut() = Some(id);
    }

    fn open(self: &Rc<Self>, anchor: Option<Anchor>) {
        if let Some(o) = &self.outside {
            o.opened();
        }
        if let Some(name) = anchor.as_ref().and_then(|a| a.monitor.clone())
            && let Some(m) = find_monitor(&name)
        {
            self.window.set_monitor(Some(&m));
        }
        self.stage.set_anchor(anchor);
        let was_visible = self.visible.replace(true);
        if !was_visible && !self.shooting.get() {
            let today = Local::now().date_naive();
            self.selected_month.set(today.month());
            self.selected_day.set(Some((today.month(), today.day())));
            self.held_key.set(None);
        }
        self.render();
        self.window.set_visible(true);
        self.window.present();
        if !was_visible && !self.shooting.get() {
            if !paths::is_isolated() {
                bar_anchor::drawers::opened("daypress");
            }
            self.spring.play_in(0);
        }
    }

    /// Whether a toggle is the rest of the click on the bar icon that closed
    /// the drawer.
    fn swallow_toggle(&self) -> bool {
        self.outside.as_ref().is_some_and(|o| o.swallow_toggle())
    }

    fn hide(self: &Rc<Self>) {
        if !self.visible.replace(false) {
            return;
        }
        if let Some(o) = &self.outside {
            o.closing();
        }
        let w = Rc::downgrade(self);
        self.spring.play_out(move || {
            if let Some(d) = w.upgrade()
                && !d.visible.get()
            {
                d.window.set_visible(false);
            }
        });
    }

    fn set_tab(self: &Rc<Self>, tab: Tab) {
        if tab != self.tab.get() {
            self.tab.set(tab);
            self.render();
        }
    }

    fn preview_texture(
        &self,
        almanac: &Almanac,
        plate: &Plate,
        theme_name: &str,
        cfg: &Config,
        show_card: bool,
        w: u32,
    ) -> Option<gdk::MemoryTexture> {
        let key = PreviewKey {
            plate_id: plate.id.clone(),
            theme: theme_name.to_string(),
            show_card,
            width: w,
            look: (cfg.nord_embrace.to_bits(), cfg.show_matte, cfg.custom_bg.clone()),
            files: (mtime(&almanac.svg_path(&plate.id)), mtime(&almanac.dir.join("almanac.toml"))),
        };
        if let Some(tex) = self.textures.borrow().get(&key) {
            return Some(tex.clone());
        }
        let h = ((w as f64) * 9.0 / 16.0).round().max(1.0) as u32;
        let raw_svg = almanac.read_svg(&plate.id).ok()?;
        let theme =
            ThemePreset::parse(theme_name, cfg.custom_bg.as_deref()).unwrap_or(ThemePreset::Nord);
        let label = format!("DAYPRESS - NO. {:03}", plate.number);
        let opts = options_from_config(cfg, &theme, w, h, show_card, Some(&label));
        let rgba = render::render_to_rgba(&raw_svg, plate, &opts).ok()?;
        let bytes = glib::Bytes::from_owned(rgba);
        let tex = gdk::MemoryTexture::new(
            w as i32,
            h as i32,
            gdk::MemoryFormat::R8g8b8a8,
            &bytes,
            (w * 4) as usize,
        );
        let mut textures = self.textures.borrow_mut();
        if textures.len() >= TEXTURES_KEPT {
            textures.clear();
        }
        textures.insert(key, tex.clone());
        Some(tex)
    }

    fn clear_content(&self) {
        while let Some(child) = self.content.first_child() {
            self.content.remove(&child);
        }
    }

    fn update_header(&self, loaded: &Loaded, today: NaiveDate) {
        let Loaded { cfg, state, .. } = loaded;
        let alm = loaded.almanac.as_ref();
        let lamp_data = loaded.lamp(today);
        let status_cls = lamp_data.class.as_str();
        for cls in ["pinned", "low", "error", "armed"] {
            self.lamp.remove_css_class(cls);
            self.chip.remove_css_class(cls);
        }
        self.lamp.add_css_class(status_cls);
        self.chip.add_css_class(status_cls);
        let chip_txt = match status_cls {
            "pinned" => "pinned",
            "low" => "low stock",
            "error" => "error",
            _ => "active",
        };
        self.chip.set_text(chip_txt);

        let theme_name = state.theme_override.as_deref().unwrap_or(&cfg.theme);
        if !loaded.errors.is_empty() {
            self.sub.set_text("Setup needs attention");
        } else if let Some(a) = alm
            && let Some(p) = resolve_active_plate(a, state, cfg, today)
        {
            self.sub.set_text(&format!("{} ({})", p.latin, theme_name));
        } else if let Some(a) = alm {
            self.sub.set_text(&format!("{} plates ready ({})", a.plates.len(), theme_name));
        } else {
            self.sub.set_text("No plates directory found");
        }
    }

    pub fn render(self: &Rc<Self>) {
        let loaded = Loaded::read();
        let today = Local::now().date_naive();

        self.update_header(&loaded, today);
        let cur_tab = self.tab.get();
        for (t, b) in &self.tabs {
            if *t == cur_tab {
                b.add_css_class("active");
            } else {
                b.remove_css_class("active");
            }
        }

        self.clear_content();
        let Loaded { cfg, state, almanac, errors, .. } = &loaded;
        if let Some(e) = &state.last_error {
            self.content.append(&error_card("LAST APPLY FAILED", e));
        }
        // Defaults standing in for a file that can't be read would only
        // mislead, and every command would refuse it too.
        for e in errors {
            self.content.append(&error_card("SETUP PROBLEM", e));
        }
        let Some(almanac) = almanac.as_ref().filter(|_| errors.is_empty()) else { return };

        match cur_tab {
            Tab::Today => self.render_today(almanac, state, cfg, today),
            Tab::Calendar => self.render_calendar(almanac, state, cfg, today),
            Tab::Catalog => self.render_catalog(almanac, state, cfg),
        }
    }

    fn render_today(self: &Rc<Self>, alm: &Almanac, state: &State, cfg: &Config, today: NaiveDate) {
        let theme_name = state.theme_override.as_deref().unwrap_or(&cfg.theme);
        let show_card = state.show_card_override.unwrap_or(cfg.show_card);
        let Some(plate) = resolve_active_plate(alm, state, cfg, today) else {
            let c = gtk::Box::new(gtk::Orientation::Vertical, 6);
            c.add_css_class("card");
            c.append(&wrapped("Almanac has no active unflagged plates.", &["dim"]));
            self.content.append(&c);
            return;
        };

        // Preview frame
        let frame = gtk::Box::new(gtk::Orientation::Vertical, 0);
        frame.add_css_class("preview-frame");
        if let Some(tex) = self.preview_texture(alm, plate, theme_name, cfg, show_card, 384) {
            let pic = gtk::Picture::for_paintable(&tex);
            pic.set_can_shrink(true);
            pic.set_content_fit(gtk::ContentFit::Contain);
            pic.set_size_request(362, 204);
            frame.append(&pic);
        }
        self.content.append(&frame);

        // Specimen metadata card
        let card = gtk::Box::new(gtk::Orientation::Vertical, 6);
        card.add_css_class("card");

        let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let titles = gtk::Box::new(gtk::Orientation::Vertical, 1);
        titles.set_hexpand(true);
        titles.append(&ellipsized(&plate.latin, &["species-latin"]));
        titles.append(&ellipsized(
            &format!("{} - {}", plate.common, plate.family),
            &["species-common"],
        ));
        let flagged = state.flagged.get(&plate.id);
        if let Some(reason) = flagged {
            titles.append(&ellipsized(&format!("Flagged: {reason}"), &["flag-note"]));
        }
        top.append(&titles);

        let badge = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        badge.add_css_class("cat-badge");
        badge.set_valign(gtk::Align::Start);
        badge.append(&icons::category_icon(plate.category, 13));
        badge.append(&label(plate.category.label(), &["small"]));
        top.append(&badge);
        card.append(&top);

        card.append(&label("IDENTIFICATION", &["key-tag"]));
        card.append(&wrapped(&plate.id_key, &["species-meta"]));
        card.append(&label("FIELD NOTE", &["key-tag"]));
        card.append(&wrapped(&plate.note, &["species-meta"]));
        self.content.append(&card);

        // Actions
        let actions = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        actions.set_homogeneous(true);

        let b_next = gtk::Button::with_label("Next");
        b_next.add_css_class("action");
        let w = Rc::downgrade(self);
        b_next.connect_clicked(move |_| {
            if let Some(d) = w.upgrade() {
                d.send_cli(["next"]);
            }
        });

        let is_flagged = flagged.is_some();
        let pinned = state.pinned_plate.is_some();
        let b_pin = gtk::Button::with_label(if pinned { "Unpin" } else { "Pin" });
        b_pin.add_css_class("action");
        b_pin.set_sensitive(pinned || !is_flagged);
        if pinned {
            b_pin.add_css_class("active");
        }
        let w = Rc::downgrade(self);
        let plate_id = plate.id.clone();
        b_pin.connect_clicked(move |_| {
            if let Some(d) = w.upgrade() {
                if pinned {
                    d.send_cli(["pin", "off"]);
                } else {
                    d.send_cli(["pin", &plate_id]);
                }
            }
        });

        let b_card = gtk::Button::with_label(if show_card { "Card On" } else { "Card Off" });
        b_card.add_css_class("action");
        if show_card {
            b_card.add_css_class("active");
        }
        let w = Rc::downgrade(self);
        b_card.connect_clicked(move |_| {
            if let Some(d) = w.upgrade() {
                d.toggle_card();
            }
        });

        let b_flag = gtk::Button::with_label(if is_flagged { "Unflag" } else { "Flag" });
        b_flag.add_css_class("action");
        if !is_flagged {
            b_flag.add_css_class("danger");
        }
        let w = Rc::downgrade(self);
        let pid = plate.id.clone();
        b_flag.connect_clicked(move |_| {
            if let Some(d) = w.upgrade() {
                if is_flagged {
                    d.send_cli(["unban", &pid]);
                } else {
                    d.send_cli(["ban", &pid, "--reason", "flagged from drawer"]);
                }
            }
        });

        for b in [&b_next, &b_pin, &b_card, &b_flag] {
            b.set_focus_on_click(false);
            actions.append(b);
        }
        self.content.append(&actions);

        // Theme bar
        self.content.append(&label("THEME PRESET", &["section-label"]));
        let trow = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        trow.set_homogeneous(true);
        for (slug, lbl) in THEMES {
            let b = gtk::Button::with_label(lbl);
            b.add_css_class("pill");
            b.set_focus_on_click(false);
            if theme_name == slug {
                b.add_css_class("active");
            }
            let w = Rc::downgrade(self);
            b.connect_clicked(move |_| {
                if let Some(d) = w.upgrade() {
                    d.send_cli(["theme", slug]);
                }
            });
            trow.append(&b);
        }
        self.content.append(&trow);
    }

    fn render_calendar(
        self: &Rc<Self>,
        alm: &Almanac,
        state: &State,
        cfg: &Config,
        today: NaiveDate,
    ) {
        let sel_m = self.selected_month.get().clamp(1, 12);
        let mgrid = gtk::Grid::new();
        mgrid.set_column_spacing(6);
        mgrid.set_row_spacing(6);
        mgrid.set_column_homogeneous(true);

        for m in 1..=12u32 {
            let mt = month_theme(m);
            let count = alm.for_month(m).len();
            let b = gtk::Button::new();
            b.add_css_class("month-tile");
            b.set_focus_on_click(false);
            b.set_tooltip_text(Some(&format!("{} - {}", mt.name, mt.focus)));
            if m == sel_m {
                b.add_css_class("active");
            }

            let inner = gtk::Box::new(gtk::Orientation::Vertical, 4);
            let top = gtk::Box::new(gtk::Orientation::Horizontal, 4);
            let mname = label(mt.short, &["month-short"]);
            mname.set_hexpand(true);
            let cnt = label(&count.to_string(), &["month-count"]);
            top.append(&mname);
            top.append(&cnt);
            inner.append(&top);

            let glyphs = gtk::Box::new(gtk::Orientation::Horizontal, 3);
            for &cat in mt.categories.iter().take(4) {
                glyphs.append(&icons::category_icon(cat, 13));
            }
            inner.append(&glyphs);
            b.set_child(Some(&inner));

            let w = Rc::downgrade(self);
            b.connect_clicked(move |_| {
                if let Some(d) = w.upgrade() {
                    d.selected_month.set(m);
                    d.selected_day.set(Some((m, 1)));
                    d.render();
                }
            });

            let col = ((m - 1) % 4) as i32;
            let row = ((m - 1) / 4) as i32;
            mgrid.attach(&b, col, row, 1, 1);
        }
        self.content.append(&mgrid);

        let mt = month_theme(sel_m);
        let year = today.year();
        self.content.append(&label(
            &format!("{} {} - {}", mt.name.to_uppercase(), year, mt.focus),
            &["section-label"],
        ));

        let dgrid = gtk::Grid::new();
        dgrid.set_column_spacing(4);
        dgrid.set_row_spacing(4);
        dgrid.set_column_homogeneous(true);
        for (idx, h) in ["S", "M", "T", "W", "T", "F", "S"].iter().enumerate() {
            let lbl = label(h, &["cal-head"]);
            lbl.set_xalign(0.5);
            dgrid.attach(&lbl, idx as i32, 0, 1, 1);
        }

        let first = NaiveDate::from_ymd_opt(year, sel_m, 1).unwrap_or(today);
        let start_col = first.weekday().num_days_from_sunday() as i32;
        let ndays = days_in_month(year, sel_m);
        let sel_day =
            self.selected_day.get().and_then(|(m, day)| if m == sel_m { Some(day) } else { None });

        for day in 1..=ndays {
            let date = NaiveDate::from_ymd_opt(year, sel_m, day).unwrap_or(today);
            let mm_dd = mm_dd_key(date);
            let slot_plate = state.assigned(alm, date).map(|c| c.plate);
            let slot_flagged = slot_plate.is_some_and(|p| state.is_flagged(&p.id));

            let btn = gtk::Button::new();
            btn.add_css_class("day-tile");
            btn.set_focus_on_click(false);
            if date == today {
                btn.add_css_class("today");
            }
            if sel_day == Some(day) {
                btn.add_css_class("selected");
            }
            if slot_plate.is_none() {
                btn.add_css_class("empty-day");
            }

            let box_d = gtk::Box::new(gtk::Orientation::Vertical, 1);
            box_d.set_halign(gtk::Align::Center);
            let num = label(&day.to_string(), &["day-num"]);
            num.set_xalign(0.5);
            box_d.append(&num);

            if let Some(p) = slot_plate {
                let dot = gtk::Label::new(None);
                dot.set_markup(&format!(
                    "<span foreground=\"{}\" size=\"x-small\">{}</span>",
                    p.category.nord_hex(),
                    if slot_flagged { "\u{25cb}" } else { "\u{25cf}" },
                ));
                let note = if slot_flagged { ", flagged" } else { "" };
                btn.set_tooltip_text(Some(&format!("{}: {} ({}){note}", mm_dd, p.latin, p.common)));
                if slot_flagged {
                    btn.add_css_class("flagged");
                }
                box_d.append(&dot);
            } else {
                let dot = gtk::Label::new(Some("-"));
                dot.add_css_class("dim");
                box_d.append(&dot);
            }
            btn.set_child(Some(&box_d));

            let w = Rc::downgrade(self);
            btn.connect_clicked(move |_| {
                if let Some(d) = w.upgrade() {
                    d.selected_day.set(Some((sel_m, day)));
                    d.render();
                }
            });

            let cell = start_col + (day as i32 - 1);
            dgrid.attach(&btn, cell % 7, 1 + cell / 7, 1, 1);
        }
        self.content.append(&dgrid);

        // Selected day inspection card
        let day = sel_day.unwrap_or(1).min(ndays);
        let sel_date = NaiveDate::from_ymd_opt(year, sel_m, day).unwrap_or(today);
        let resolved = state.assigned(alm, sel_date).map(|c| c.plate);

        let detail = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        detail.add_css_class("card");
        if let Some(p) = resolved {
            let theme_name = state.theme_override.as_deref().unwrap_or(&cfg.theme);
            if let Some(tex) = self.preview_texture(alm, p, theme_name, cfg, false, 144) {
                let frame = gtk::Box::new(gtk::Orientation::Vertical, 0);
                frame.add_css_class("preview-frame");
                let pic = gtk::Picture::for_paintable(&tex);
                pic.set_can_shrink(true);
                pic.set_content_fit(gtk::ContentFit::Contain);
                pic.set_size_request(132, 74);
                frame.append(&pic);
                detail.append(&frame);
            }
            let info = gtk::Box::new(gtk::Orientation::Vertical, 3);
            info.set_hexpand(true);
            info.append(&label(
                &format!("{} - Plate #{:03}", sel_date.format("%b %d"), p.number),
                &["key-tag"],
            ));
            let flagged = state.is_flagged(&p.id);
            info.append(&ellipsized(&p.latin, &["species-common"]));
            info.append(&ellipsized(&p.common, &["species-meta"]));
            if flagged {
                info.append(&label("Flagged: skipped on its day", &["flag-note"]));
            }

            let btns = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            let b_apply = gtk::Button::with_label("Apply Today");
            b_apply.add_css_class("action");
            b_apply.set_sensitive(!flagged);
            b_apply.set_focus_on_click(false);
            let w = Rc::downgrade(self);
            let pid = p.id.clone();
            b_apply.connect_clicked(move |_| {
                if let Some(d) = w.upgrade() {
                    d.send_cli(["apply", "--plate", &pid]);
                }
            });
            let b_pin = gtk::Button::with_label("Pin");
            b_pin.add_css_class("action");
            b_pin.set_sensitive(!flagged);
            b_pin.set_focus_on_click(false);
            let w = Rc::downgrade(self);
            let pid2 = p.id.clone();
            b_pin.connect_clicked(move |_| {
                if let Some(d) = w.upgrade() {
                    d.send_cli(["pin", &pid2]);
                }
            });
            btns.append(&b_apply);
            btns.append(&b_pin);
            info.append(&btns);
            detail.append(&info);
        } else {
            let seasonal_n = alm.for_month(sel_m).len();
            let noun = if seasonal_n == 1 { "plate matches" } else { "plates match" };
            detail.append(&wrapped(
                &format!(
                    "{}: no fixed plate assigned yet ({seasonal_n} curated {noun} {}). Seasonal picks rotate dynamically here.",
                    sel_date.format("%b %d"),
                    mt.name
                ),
                &["species-meta"],
            ));
        }
        self.content.append(&detail);
    }

    fn render_catalog(self: &Rc<Self>, alm: &Almanac, state: &State, cfg: &Config) {
        self.content.append(&label("REPRESENTATION BIAS", &["section-label"]));
        let bias_grid = gtk::Grid::new();
        bias_grid.set_column_spacing(6);
        bias_grid.set_row_spacing(6);
        bias_grid.set_column_homogeneous(true);

        for (idx, &cat) in Category::ALL.iter().enumerate() {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
            row.add_css_class("bias-row");
            row.append(&icons::category_icon(cat, 13));
            let short = if cat == Category::Leaf { "Leaf" } else { cat.label() };
            let name = label(short, &["small"]);
            name.set_hexpand(true);
            row.append(&name);

            let cur_w = state.weight(cat);
            for wt in [0u8, 1, 2] {
                let b = gtk::Button::with_label(&format!("{wt}x"));
                b.add_css_class("bias-seg");
                b.set_focus_on_click(false);
                if cur_w == wt {
                    b.add_css_class("active");
                }
                let w = Rc::downgrade(self);
                b.connect_clicked(move |_| {
                    if let Some(d) = w.upgrade() {
                        d.send_cli(["bias", cat.slug(), &wt.to_string()]);
                    }
                });
                row.append(&b);
            }
            bias_grid.attach(&row, (idx % 2) as i32, (idx / 2) as i32, 1, 1);
        }
        self.content.append(&bias_grid);

        // Filter bar
        let fwrap = gtk::FlowBox::new();
        fwrap.set_selection_mode(gtk::SelectionMode::None);
        fwrap.set_column_spacing(4);
        fwrap.set_row_spacing(4);
        fwrap.set_max_children_per_line(6);

        let cur_filter = self.filter.get();
        let mut filters = vec![CatFilter::All];
        for c in Category::ALL {
            filters.push(CatFilter::Category(c));
        }
        filters.push(CatFilter::Flagged);

        for flt in filters {
            let b = gtk::Button::with_label(flt.label());
            b.add_css_class("pill");
            b.set_focus_on_click(false);
            if flt == cur_filter {
                b.add_css_class("active");
            }
            let w = Rc::downgrade(self);
            b.connect_clicked(move |_| {
                if let Some(d) = w.upgrade() {
                    d.filter.set(flt);
                    d.page.set(0);
                    d.render();
                }
            });
            fwrap.insert(&b, -1);
        }
        self.content.append(&fwrap);

        // Catalog grid (2 columns)
        let theme_name = state.theme_override.as_deref().unwrap_or(&cfg.theme);
        let filtered: Vec<&Plate> = alm
            .plates
            .iter()
            .filter(|p| match cur_filter {
                CatFilter::All => true,
                CatFilter::Category(c) => p.category == c,
                CatFilter::Flagged => state.is_flagged(&p.id),
            })
            .collect();

        let pages = filtered.len().div_ceil(PAGE).max(1);
        let page = self.page.get().min(pages - 1);
        self.page.set(page);
        let shown = &filtered[page * PAGE..filtered.len().min((page + 1) * PAGE)];
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let count = if pages == 1 {
            format!("PLATES ({})", filtered.len())
        } else {
            let first = page * PAGE + 1;
            format!("PLATES ({first}-{} OF {})", page * PAGE + shown.len(), filtered.len())
        };
        let count = label(&count, &["section-label"]);
        count.set_hexpand(true);
        head.append(&count);
        if pages > 1 {
            for (text, tip, to) in [
                ("\u{2039}", "Earlier plates", page.checked_sub(1)),
                ("\u{203a}", "Later plates", Some(page + 1).filter(|p| *p < pages)),
            ] {
                let b = gtk::Button::with_label(text);
                b.add_css_class("pill");
                b.set_focus_on_click(false);
                b.set_tooltip_text(Some(tip));
                b.set_sensitive(to.is_some());
                let w = Rc::downgrade(self);
                b.connect_clicked(move |_| {
                    if let (Some(d), Some(to)) = (w.upgrade(), to) {
                        d.page.set(to);
                        d.render();
                    }
                });
                head.append(&b);
            }
        }
        self.content.append(&head);

        let grid = gtk::Grid::new();
        grid.set_column_spacing(8);
        grid.set_row_spacing(8);
        grid.set_column_homogeneous(true);

        for (idx, plate) in shown.iter().enumerate() {
            let is_cur = state.current_plate.as_deref() == Some(plate.id.as_str());
            let is_flag = state.is_flagged(&plate.id);

            let btn = gtk::Button::new();
            btn.add_css_class("plate-card");
            btn.set_focus_on_click(false);
            if is_cur {
                btn.add_css_class("current");
            }
            if is_flag {
                btn.add_css_class("flagged");
            }

            let card = gtk::Box::new(gtk::Orientation::Vertical, 4);
            if let Some(tex) = self.preview_texture(alm, plate, theme_name, cfg, false, 160) {
                let pic = gtk::Picture::for_paintable(&tex);
                pic.set_can_shrink(true);
                pic.set_content_fit(gtk::ContentFit::Contain);
                pic.set_size_request(156, 88);
                card.append(&pic);
            }
            let title = label(&plate.latin, &["species-common"]);
            title.set_ellipsize(gtk::pango::EllipsizeMode::End);
            title.set_max_width_chars(18);
            card.append(&title);

            let meta_row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
            meta_row.append(&icons::category_icon(plate.category, 12));
            let m = label(
                &format!(
                    "#{:03} {}",
                    plate.number,
                    if is_flag { "[flagged]" } else { &plate.common }
                ),
                &["species-meta"],
            );
            m.set_ellipsize(gtk::pango::EllipsizeMode::End);
            m.set_max_width_chars(16);
            m.set_hexpand(true);
            meta_row.append(&m);
            card.append(&meta_row);

            btn.set_child(Some(&card));
            let w = Rc::downgrade(self);
            let pid = plate.id.clone();
            btn.connect_clicked(move |_| {
                if let Some(d) = w.upgrade() {
                    if is_flag {
                        d.send_cli(["unban", &pid]);
                    } else {
                        d.send_cli(["apply", "--plate", &pid]);
                    }
                }
            });

            grid.attach(&btn, (idx % 2) as i32, (idx / 2) as i32, 1, 1);
        }
        if shown.len() == 1 {
            grid.attach(&gtk::Box::new(gtk::Orientation::Horizontal, 0), 1, 0, 1, 1);
        }
        self.content.append(&grid);
    }

    /// Headless screenshot capture (`GDK_BACKEND=broadway`) for docs & visual tests.
    /// `saved` is set once the picture is on disk.
    pub fn shoot(
        self: &Rc<Self>,
        out: String,
        tab: Tab,
        app: gtk::Application,
        saved: Rc<Cell<bool>>,
    ) {
        self.shooting.set(true);
        if tab == Tab::Calendar {
            self.selected_month.set(12);
            self.selected_day.set(Some((12, 6)));
        }
        self.tab.set(tab);
        let width = self.cfg.borrow().bar.drawer_width.max(404) + 48;
        self.window.set_default_size(width, 980);
        self.open(None);
        let d = self.clone();
        glib::timeout_add_local_once(Duration::from_millis(800), move || {
            d.spring.settle();
            let tries = Rc::new(Cell::new(0));
            glib::timeout_add_local(Duration::from_millis(100), move || {
                let widget: gtk::Widget = d.spring.clone().upcast();
                let (wd, ht) = (widget.width(), widget.height());
                tries.set(tries.get() + 1);
                if wd > 0 && ht > 0 {
                    let paintable = gtk::WidgetPaintable::new(Some(&widget));
                    let snapshot = gtk::Snapshot::new();
                    paintable.snapshot(&snapshot, wd as f64, ht as f64);
                    if let (Some(node), Some(renderer)) =
                        (snapshot.to_node(), widget.native().and_then(|n| n.renderer()))
                    {
                        let tex = renderer.render_texture(&node, None);
                        match tex.save_to_png(&out) {
                            Ok(()) => {
                                saved.set(true);
                                println!("{out} {wd}x{ht}");
                            }
                            Err(e) => eprintln!("daypress-board: {e}"),
                        }
                        app.quit();
                        return glib::ControlFlow::Break;
                    }
                }
                if tries.get() < 50 {
                    glib::ControlFlow::Continue
                } else {
                    eprintln!("daypress-board: nothing to draw ({wd}x{ht})");
                    app.quit();
                    glib::ControlFlow::Break
                }
            });
        });
    }
}
