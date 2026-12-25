//! What AppKit itself says about text, controls, colors and symbols, and a few
//! things of its own to photograph.

use std::process::ExitCode;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSAlert, NSAlertStyle, NSApplication, NSApplicationActivationPolicy, NSBezelStyle, NSButton,
    NSColor, NSColorSpace, NSControlSize, NSFont, NSFontTextStyle, NSFontTextStyleBody,
    NSFontTextStyleCallout, NSFontTextStyleCaption1, NSFontTextStyleCaption2,
    NSFontTextStyleFootnote, NSFontTextStyleHeadline, NSFontTextStyleLargeTitle,
    NSFontTextStyleSubheadline, NSFontTextStyleTitle1, NSFontTextStyleTitle2,
    NSFontTextStyleTitle3, NSLayoutManager, NSMenu, NSMenuItem, NSPopUpButton, NSSearchField,
    NSSegmentedControl, NSTableView, NSTableViewRowSizeStyle, NSTableViewStyle, NSTextField,
    NSView,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSDictionary, NSString, ns_string};
use serde_json::{Map, Value, json};
use sneck_contracts::capability::Theme;

use super::symbols::{self, Wish};
use super::{system, word};

/// Everything that needs no picture.
pub fn numbers(mtm: MainThreadMarker) -> Value {
    let lines = [11.0, 12.0, 13.0, 14.0, 15.0, 17.0, 20.0, 22.0, 26.0]
        .map(|size| font(&NSFont::systemFontOfSize(size)));
    json!({
        "text styles": styles(),
        "sizes of the system": {
            "system": NSFont::systemFontSize(),
            "small": NSFont::smallSystemFontSize(),
            "label": NSFont::labelFontSize(),
            "menu": font(&NSFont::menuFontOfSize(0.0)),
        },
        "lines of the system font": lines,
        "controls": controls(mtm),
        "tables": tables(mtm),
        "menus": menus(mtm),
        "colors": { "dark": colors(Theme::Dark), "light": colors(Theme::Light) },
        "symbols": symbols_of(mtm),
    })
}

fn font(font: &NSFont) -> Value {
    json!({
        "name": font.fontName().to_string(),
        "size": font.pointSize(),
        "ascender": font.ascender(),
        "descender": font.descender(),
        "leading": font.leading(),
        "cap height": font.capHeight(),
        "x height": font.xHeight(),
        "line": NSLayoutManager::new().defaultLineHeightForFont(font),
    })
}

fn styles() -> Value {
    // SAFETY: Constants of AppKit that never change.
    let styles: [(&str, &NSFontTextStyle); 11] = unsafe {
        [
            ("large title", NSFontTextStyleLargeTitle),
            ("title 1", NSFontTextStyleTitle1),
            ("title 2", NSFontTextStyleTitle2),
            ("title 3", NSFontTextStyleTitle3),
            ("headline", NSFontTextStyleHeadline),
            ("body", NSFontTextStyleBody),
            ("callout", NSFontTextStyleCallout),
            ("subheadline", NSFontTextStyleSubheadline),
            ("footnote", NSFontTextStyleFootnote),
            ("caption 1", NSFontTextStyleCaption1),
            ("caption 2", NSFontTextStyleCaption2),
        ]
    };
    let all: Map<_, _> = styles
        .into_iter()
        .map(|(name, style)| {
            // SAFETY: No options, so there is none of a wrong type.
            let found =
                unsafe { NSFont::preferredFontForTextStyle_options(style, &NSDictionary::new()) };
            (name.to_owned(), font(&found))
        })
        .collect();
    Value::Object(all)
}

const SIZES: [(&str, NSControlSize); 5] = [
    ("mini", NSControlSize::Mini),
    ("small", NSControlSize::Small),
    ("regular", NSControlSize::Regular),
    ("large", NSControlSize::Large),
    ("extra large", NSControlSize::ExtraLarge),
];

fn button(mtm: MainThreadMarker, title: &str) -> Retained<NSButton> {
    // SAFETY: Nothing happens when somebody presses it.
    unsafe { NSButton::buttonWithTitle_target_action(&NSString::from_str(title), None, None, mtm) }
}

fn controls(mtm: MainThreadMarker) -> Value {
    let mut all = Vec::new();
    for (name, size) in SIZES {
        let search = NSSearchField::new(mtm);
        search.setControlSize(size);
        let push = button(mtm, "Convert");
        push.setControlSize(size);
        let glass = button(mtm, "Convert");
        glass.setBezelStyle(NSBezelStyle::Glass);
        glass.setControlSize(size);
        let popup = NSPopUpButton::new(mtm);
        popup.addItemWithTitle(ns_string!("Convert"));
        popup.setControlSize(size);
        let choices = NSSegmentedControl::new(mtm);
        choices.setSegmentCount(2);
        choices.setLabel_forSegment(ns_string!("Apps"), 0);
        choices.setLabel_forSegment(ns_string!("Files"), 1);
        choices.setControlSize(size);
        let fits = |view: &NSView, font: Option<Retained<NSFont>>| {
            let whole = view.fittingSize();
            json!({
                "size": [whole.width, whole.height],
                "font for the size": NSFont::systemFontSizeForControlSize(size),
                "font": font.map(|font| json!([font.fontName().to_string(), font.pointSize()])),
            })
        };
        all.push(json!({
            "control size": name,
            "search field": fits(&search, search.font()),
            "push button": fits(&push, push.font()),
            "glass button": fits(&glass, glass.font()),
            "pop-up button": fits(&popup, popup.font()),
            "segments": fits(&choices, choices.font()),
        }));
    }
    Value::Array(all)
}

fn tables(mtm: MainThreadMarker) -> Value {
    let mut all = Vec::new();
    for (style_name, style) in [
        ("inset", NSTableViewStyle::Inset),
        ("source list", NSTableViewStyle::SourceList),
        ("full width", NSTableViewStyle::FullWidth),
        ("plain", NSTableViewStyle::Plain),
    ] {
        for (size_name, size) in [
            ("default", NSTableViewRowSizeStyle::Default),
            ("custom", NSTableViewRowSizeStyle::Custom),
            ("small", NSTableViewRowSizeStyle::Small),
            ("medium", NSTableViewRowSizeStyle::Medium),
            ("large", NSTableViewRowSizeStyle::Large),
        ] {
            let table = NSTableView::new(mtm);
            table.setStyle(style);
            table.setRowSizeStyle(size);
            let between = table.intercellSpacing();
            all.push(json!({
                "style": style_name,
                "rows": size_name,
                "row height": table.rowHeight(),
                "between cells": [between.width, between.height],
            }));
        }
    }
    Value::Array(all)
}

fn menu(mtm: MainThreadMarker, titles: &[&str], symbol: Option<&str>) -> Retained<NSMenu> {
    let menu = NSMenu::new(mtm);
    for title in titles {
        if title.is_empty() {
            menu.addItem(&NSMenuItem::separatorItem(mtm));
            continue;
        }
        // SAFETY: An item that does nothing.
        let item = unsafe {
            menu.addItemWithTitle_action_keyEquivalent(
                &NSString::from_str(title),
                None,
                ns_string!(""),
            )
        };
        if let Some(symbol) = symbol {
            item.setImage(symbols::find(&Wish::new(symbol, 13.0, 400.0, "medium", 2.0)).as_deref());
        }
    }
    menu
}

/// The height of an item and of a line, from menus that differ by one of them.
fn menus(mtm: MainThreadMarker) -> Value {
    let size = |titles: &[&str], symbol| {
        let size = menu(mtm, titles, symbol).size();
        json!([size.width, size.height])
    };
    json!({
        "one item": size(&["Copy"], None),
        "two items": size(&["Copy", "Copy"], None),
        "ten items": size(&["Copy"; 10], None),
        "two items with a line": size(&["Copy", "", "Copy"], None),
        "one item with a symbol": size(&["Copy"], Some("doc.on.doc")),
        "two items with a symbol": size(&["Copy", "Copy"], Some("doc.on.doc")),
    })
}

type Named = (&'static str, fn() -> Retained<NSColor>);

const COLORS: [Named; 36] = [
    ("label", NSColor::labelColor),
    ("secondary label", NSColor::secondaryLabelColor),
    ("tertiary label", NSColor::tertiaryLabelColor),
    ("quaternary label", NSColor::quaternaryLabelColor),
    ("placeholder text", NSColor::placeholderTextColor),
    ("text", NSColor::textColor),
    ("selected text", NSColor::selectedTextColor),
    (
        "selected text background",
        NSColor::selectedTextBackgroundColor,
    ),
    ("control accent", NSColor::controlAccentColor),
    (
        "selected content background",
        NSColor::selectedContentBackgroundColor,
    ),
    (
        "unemphasized selected content background",
        NSColor::unemphasizedSelectedContentBackgroundColor,
    ),
    (
        "unemphasized selected text",
        NSColor::unemphasizedSelectedTextColor,
    ),
    (
        "alternate selected control text",
        NSColor::alternateSelectedControlTextColor,
    ),
    (
        "selected menu item text",
        NSColor::selectedMenuItemTextColor,
    ),
    ("separator", NSColor::separatorColor),
    ("grid", NSColor::gridColor),
    ("link", NSColor::linkColor),
    ("keyboard focus", NSColor::keyboardFocusIndicatorColor),
    ("window background", NSColor::windowBackgroundColor),
    ("control background", NSColor::controlBackgroundColor),
    ("text background", NSColor::textBackgroundColor),
    ("system fill", NSColor::systemFillColor),
    ("secondary system fill", NSColor::secondarySystemFillColor),
    ("tertiary system fill", NSColor::tertiarySystemFillColor),
    ("quaternary system fill", NSColor::quaternarySystemFillColor),
    ("quinary system fill", NSColor::quinarySystemFillColor),
    ("system red", NSColor::systemRedColor),
    ("system orange", NSColor::systemOrangeColor),
    ("system yellow", NSColor::systemYellowColor),
    ("system green", NSColor::systemGreenColor),
    ("system mint", NSColor::systemMintColor),
    ("system teal", NSColor::systemTealColor),
    ("system blue", NSColor::systemBlueColor),
    ("system indigo", NSColor::systemIndigoColor),
    ("system purple", NSColor::systemPurpleColor),
    ("system gray", NSColor::systemGrayColor),
];

/// The colors in sRGB: red, green and blue from 0 to 255, and how solid it is.
fn colors(theme: Theme) -> Value {
    let found = std::cell::RefCell::new(Map::new());
    let look = RcBlock::new(|| {
        for (name, color) in COLORS {
            let value = color()
                .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                .map(|color| {
                    let part = |value: f64| (value * 255.0).round();
                    json!([
                        part(color.redComponent()),
                        part(color.greenComponent()),
                        part(color.blueComponent()),
                        (color.alphaComponent() * 1000.0).round() / 1000.0,
                    ])
                });
            found
                .borrow_mut()
                .insert(name.to_owned(), value.unwrap_or_default());
        }
    });
    match system::appearance(theme) {
        Some(appearance) => appearance.performAsCurrentDrawingAppearance(&look),
        None => eprintln!("there is no look for {}", word(theme)),
    }
    Value::Object(found.take())
}

/// Symbols of different shapes, in the sizes and weights that come into question.
fn symbols_of(mtm: MainThreadMarker) -> Value {
    let names = [
        "clock",
        "timer",
        "doc",
        "cloud.sun",
        "ticket",
        "trash",
        "magnifyingglass",
        "gearshape",
        "circle",
        "app",
        "doc.on.doc",
        "envelope",
        "folder",
        "wifi",
        "textformat",
        "lock.shield",
        "person.crop.circle",
        "chevron.right",
        "xmark",
        "return",
        "no.such.symbol",
    ];
    let mut all = Vec::new();
    for name in names {
        for size in [11.0, 13.0, 15.0, 17.0, 20.0, 22.0] {
            all.push(symbols::numbers(
                mtm,
                &Wish::new(name, size, 400.0, "medium", 4.0),
            ));
        }
        for (weight, scale) in [
            (400.0, "small"),
            (400.0, "large"),
            (500.0, "medium"),
            (600.0, "medium"),
        ] {
            all.push(symbols::numbers(
                mtm,
                &Wish::new(name, 13.0, weight, scale, 4.0),
            ));
        }
    }
    Value::Array(all)
}

/// Shows an alert of the system, until somebody ends this process.
pub fn alert(theme: Theme) -> ExitCode {
    let mtm = MainThreadMarker::new().expect("a program starts on its main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    app.setAppearance(system::appearance(theme).as_deref());
    #[expect(deprecated, reason = "the newer one asks, and may be refused")]
    app.activateIgnoringOtherApps(true);
    let alert = NSAlert::new(mtm);
    alert.setAlertStyle(NSAlertStyle::Warning);
    alert.setMessageText(ns_string!("Empty the Trash of this Mac?"));
    alert.setInformativeText(ns_string!(
        "The 12 items in it are gone for good. You cannot take this back."
    ));
    let first = alert.addButtonWithTitle(ns_string!("Empty Trash"));
    first.setHasDestructiveAction(true);
    alert.addButtonWithTitle(ns_string!("Cancel"));
    alert.runModal();
    ExitCode::SUCCESS
}

/// A sheet with text and controls of AppKit, to compare a page with. It is as wide
/// and as high as `text::SHEET` and shows the same words in the same places.
pub fn sheet(mtm: MainThreadMarker, texts: &[&str], size: CGSize) -> Retained<NSView> {
    let sheet = NSView::initWithFrame(
        NSView::alloc(mtm),
        CGRect::new(CGPoint::new(0.0, 0.0), size),
    );
    for (text, points, weight, [x, y]) in super::text::places(texts) {
        let label = NSTextField::labelWithString(&NSString::from_str(text), mtm);
        label.setFont(Some(&NSFont::systemFontOfSize_weight(
            points,
            symbols::weight(weight),
        )));
        label.setTextColor(Some(&NSColor::textColor()));
        label.sizeToFit();
        let own = label.frame().size;
        // Its first line begins at the same height as the box of the page.
        label.setFrameOrigin(CGPoint::new(x, size.height - y - own.height));
        sheet.addSubview(&label);
    }
    sheet
}
