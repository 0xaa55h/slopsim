//! Type and speed of a signal: of the next one to place, or of one that stands already.

use super::pictures::Pictures;
use super::theme::{IVORY, text_font};
use super::widgets::{Button, ROW_HEIGHT, choice, note, row, title, write};
use crate::tools::SignalWish;
use bevy_egui::egui::{Align2, Ui, vec2};
use sim::signals::{MOST_WITHOUT_ETCS, SignalType, TrackSignal};

struct Kind {
    kind: SignalType,
    icon: &'static str,
    name: &'static str,
    /// Tooltips do not wrap, so lines are kept short.
    help: &'static str,
}

const fn kind(kind: SignalType, icon: &'static str, name: &'static str, help: &'static str) -> Kind {
    Kind { kind, icon, name, help }
}

static KINDS: [Kind; 12] = [
    kind(
        SignalType::Entry,
        "signal_entry",
        "Vjezdové návěstidlo",
        "Povoluje vjezd z trati do stanice.\nStojí na trati před první výhybkou stanice.\nRozsvítí ho postavená cesta.",
    ),
    kind(
        SignalType::Exit,
        "signal_exit",
        "Odjezdové návěstidlo",
        "Povoluje odjezd ze stanice na trať.\nStojí na konci staniční koleje, před výhybkami.\nRozsvítí ho postavená cesta.",
    ),
    kind(
        SignalType::Route,
        "signal_route",
        "Cestové návěstidlo",
        "Povoluje jízdu z jedné části stanice do další.\nStojí uvnitř větší stanice, mezi vjezdovým a odjezdovým.\nRozsvítí ho postavená cesta.",
    ),
    kind(
        SignalType::Block,
        "signal_block",
        "Oddílové návěstidlo",
        "Dělí trať mezi stanicemi, aby za sebou mohlo jet víc vlaků.\nPřepíná se samo podle toho, jestli je úsek za ním volný.\nV jeho úseku nesmí být výhybka.",
    ),
    kind(
        SignalType::Distant,
        "signal_distant",
        "Předvěst",
        "Předem ukazuje, co vlak čeká na dalším hlavním návěstidle.\nStojí před ním na zábrzdnou vzdálenost.\nSama vlak nezastaví.",
    ),
    kind(
        SignalType::Repeater,
        "signal_repeater",
        "Opakovací předvěst",
        "Opakuje předvěst tam, kde na hlavní návěstidlo není dobře vidět.\nStojí mezi předvěstí a hlavním návěstidlem.",
    ),
    kind(
        SignalType::Shunting,
        "signal_shunting",
        "Seřaďovací návěstidlo",
        "Povoluje posun, třeba na odstavnou kolej nebo k vagonům.\nCesta, která u něj začíná nebo končí, smí vést i na obsazenou kolej.",
    ),
    kind(
        SignalType::EtcsStop,
        "etcs_stop",
        "Stop značka ETCS",
        "Místo, kde má zastavit vlak vedený systémem ETCS.\nVe stanici nahrazuje světelné návěstidlo.\nJízdu povoluje postavená cesta.",
    ),
    kind(
        SignalType::EtcsBlock,
        "etcs_block",
        "Oddílová stop značka ETCS",
        "Dělí trať s ETCS, aby za sebou mohlo jet víc vlaků.\nNahrazuje oddílové návěstidlo a řídí se sama.",
    ),
    kind(
        SignalType::EtcsLocation,
        "etcs_location",
        "Lokalizační značka ETCS",
        "Označuje místo na trati s ETCS pro orientaci strojvedoucího.\nVlaky nezastavuje.",
    ),
    kind(
        SignalType::SpeedBoard,
        "speed_board",
        "Rychlostník",
        "Nejvyšší rychlost trati odtud až k dalšímu rychlostníku.",
    ),
    kind(
        SignalType::SpeedWarning,
        "speed_warning",
        "Předvěstník",
        "Předem ohlašuje nižší rychlost na dalším rychlostníku.\nStojí před ním na zábrzdnou vzdálenost.",
    ),
];

const LIGHT_SPEEDS: [i32; TrackSignal::LIGHT_SPEEDS.len() + 1] = {
    // The first one is up to the switches.
    let mut speeds = [0; TrackSignal::LIGHT_SPEEDS.len() + 1];
    let mut i = 0;
    while i < TrackSignal::LIGHT_SPEEDS.len() {
        speeds[i + 1] = TrackSignal::LIGHT_SPEEDS[i];
        i += 1;
    }
    speeds
};
const LEAST_BOARD_SPEED: i32 = 30;
const GREATEST_BOARD_SPEED: i32 = 200;
const TITLE_WIDTH: f32 = 56.0;
const TILE: f32 = 34.0;

pub fn name_of_signal(kind: SignalType) -> &'static str {
    KINDS.iter().find(|each| each.kind == kind).expect("every type is listed").name
}

/// Lets the player change a wish. `prefix` comes before the names of the buttons.
pub fn signal_settings(ui: &mut Ui, pictures: &Pictures, prefix: &str, columns: usize, wish: &mut SignalWish) {
    let gap = ui.spacing().item_spacing;
    ui.spacing_mut().item_spacing.y = 1.0;
    for (i, kinds) in KINDS.chunks(columns).enumerate() {
        if (i + 1) * columns >= KINDS.len() {
            // The last row of tiles is as far from what follows as everything else.
            ui.spacing_mut().item_spacing = gap;
        }
        row(ui, 1.0, TILE, |ui| {
            for (j, each) in kinds.iter().enumerate() {
                let name = format!("{prefix}Signal{}", i * columns + j);
                let tooltip = format!("{}\n{}", each.name, each.help);
                let tile = Button::icon(&name, pictures.icon(each.icon), TILE, &tooltip).coloured();
                if tile.pressed(each.kind == wish.kind).show(ui).clicked() {
                    wish.kind = each.kind;
                }
            }
        });
    }
    row(ui, 1.0, ROW_HEIGHT, |ui| choose_speed(ui, prefix, wish));
    row(ui, 1.0, ROW_HEIGHT, |ui| {
        title(ui, "Umístění", TITLE_WIDTH);
        ui.add_space(7.0);
        let help = ["Vlastní stožár vedle koleje", "Na sloupu nebo bráně troleje. Bez troleje bude stát na zemi"];
        let chosen = Some(usize::from(wish.is_hung));
        let key = format!("{prefix}Mount");
        if let Some(i) = choice(ui, &key, &["Na zemi", "Na troleji"], chosen, &help.map(String::from)) {
            wish.is_hung = i == 1;
        }
    });
}

fn choose_speed(ui: &mut Ui, prefix: &str, wish: &mut SignalWish) {
    if wish.kind.can_show_speed() {
        title(ui, "Rychlost", TITLE_WIDTH);
        ui.add_space(7.0);
        let captions = LIGHT_SPEEDS.map(|speed| if speed == 0 { "Podle výhybek".into() } else { speed.to_string() });
        let chosen = LIGHT_SPEEDS.iter().position(|speed| *speed == wish.light_speed);
        if let Some(i) = choice(ui, &format!("{prefix}SignalSpeed"), &captions, chosen, &[]) {
            wish.light_speed = LIGHT_SPEEDS[i];
        }
    } else if wish.kind.is_speed_board() {
        ui.spacing_mut().item_spacing.x = 2.0;
        title(ui, "Rychlost", TITLE_WIDTH + 6.0);
        let step = |ui: &mut Ui, name: &str, sign| Button::text(&format!("{prefix}{name}"), sign).show(ui).clicked();
        if step(ui, "Slower", "−") {
            wish.board_speed = (wish.board_speed - 10).max(LEAST_BOARD_SPEED);
        }
        let (_, rect) = ui.allocate_space(vec2(64.0, ROW_HEIGHT));
        write(ui, rect, Align2::CENTER_CENTER, &format!("{} km/h", wish.board_speed), text_font(), IVORY);
        if step(ui, "Faster", "+") {
            wish.board_speed = (wish.board_speed + 10).min(GREATEST_BOARD_SPEED);
        }
        if wish.board_speed > MOST_WITHOUT_ETCS {
            note(ui, &format!("  Nad {MOST_WITHOUT_ETCS} km/h jen na kolejích s ETCS"));
        }
    } else {
        note(ui, "Rychlost se u tohoto typu nenastavuje");
    }
}
