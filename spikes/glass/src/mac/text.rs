//! What a web page gets when it asks for the font of the system, next to what
//! AppKit gives.

use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use objc2::{AnyThread, MainThreadMarker};
use objc2_app_kit::{
    NSAppearanceCustomization, NSAttributedStringNSStringDrawing, NSFont, NSFontAttributeName,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSAttributedString, NSData, NSDictionary, NSError, NSString};
use serde_json::{Value, json};
use sneck_contracts::capability::Theme;

use super::room::Room;
use super::view::{self, Page};
use super::{Problem, native, symbols, system, word};

/// What Sneck says in many places.
const TEXTS: [&str; 10] = [
    "Convert a time zone",
    "Start a timer",
    "Check the weather",
    "Timesheet.xlsx",
    "Empty the Trash",
    "Search apps, files and commands",
    "Enter opens Notes. Nothing leaves this Mac.",
    "Sends your question to Anthropic",
    "12:45, 1,204 items, 38.5 %",
    "Illegal WiFi: Il1 O0 rn m",
];
const SIZES: [f64; 5] = [13.0, 14.0, 15.0, 17.0, 22.0];
const WEIGHTS: [f64; 4] = [400.0, 500.0, 600.0, 700.0];

/// The size of the sheet with the same words from both.
const SHEET: CGSize = CGSize::new(880.0, 560.0);

/// Every line of the sheet: its words, size, weight and upper left corner.
pub fn places<'a>(texts: &'a [&'a str]) -> impl Iterator<Item = (&'a str, f64, f64, [f64; 2])> {
    let mut y = 16.0;
    SIZES.into_iter().flat_map(move |size| {
        let top = y;
        y += WEIGHTS.len() as f64 * (size * 1.5).round() + 8.0;
        WEIGHTS
            .into_iter()
            .enumerate()
            .flat_map(move |(line, weight)| {
                let y = top + line as f64 * (size * 1.5).round();
                texts
                    .iter()
                    .zip([16.0, 440.0])
                    .map(move |(text, x)| (*text, size, weight, [x, y]))
            })
    })
}

/// Measures the ten texts in both, and photographs a sheet of each.
pub fn compare(room: &Room) -> Result<Value, Problem> {
    let page = Page {
        pages: room.folder.clone(),
        style: None,
        script: None,
        address: "-/empty".into(),
        size: SHEET,
        framed: false,
    };
    room.main(move |mtm| {
        view::open(mtm, &page)?;
        view::with(mtm, |window, _| {
            window.setAppearance(system::appearance(Theme::Light).as_deref());
            window.orderFrontRegardless();
        });
        Ok::<(), Problem>(())
    })??;
    view::settle(room)?;

    let measure = r#"(({ texts, sizes, weights }) => {
      const lines = [];
      const box = document.createElement("span");
      box.style.cssText = "position:absolute;left:0;top:0;white-space:pre;line-height:normal";
      document.body.append(box);
      for (const family of ["system-ui", "-apple-system"])
        for (const text of texts)
          for (const size of sizes)
            for (const weight of weights) {
              box.style.font = `${weight} ${size}px ${family}`;
              box.textContent = text;
              const { width, height } = box.getBoundingClientRect();
              lines.push({ family, text, size, weight, width, height });
            }
      const styles = {};
      for (const name of ["large-title", "title1", "title2", "title3", "headline", "body",
        "callout", "subheadline", "footnote", "caption1", "caption2"]) {
        box.style.font = `-apple-system-${name}`;
        const { fontSize, fontWeight, fontFamily, lineHeight } = getComputedStyle(box);
        styles[name] = { fontSize, fontWeight, fontFamily, lineHeight, height: box.getBoundingClientRect().height };
      }
      box.remove();
      return { lines, styles };
    })"#;
    let asked = json!({ "texts": TEXTS, "sizes": SIZES, "weights": WEIGHTS });
    let mut web = view::ask(room, &format!("{measure}({asked})"))?;
    let lines = web["lines"].take();
    let lines = lines.as_array().cloned().unwrap_or_default();
    let compared: Vec<Value> = room.main(move |_| lines.iter().map(beside).collect())?;
    let farthest = compared
        .iter()
        .filter_map(|line| line["difference"].as_f64())
        .fold(0.0_f64, |most, one| most.max(one.abs()));

    let mut faces = Vec::new();
    for theme in [Theme::Light, Theme::Dark] {
        faces.push(sheets(room, theme)?);
    }
    room.main(view::close)?;
    Ok(json!({
        "largest difference in width": farthest,
        "text styles in the page": web["styles"],
        "faces": faces,
        "lines": compared,
    }))
}

/// The same text in AppKit.
fn beside(line: &Value) -> Value {
    let mut line = line.clone();
    let size = line["size"].as_f64().unwrap_or(13.0);
    let weight = line["weight"].as_f64().unwrap_or(400.0);
    let font = NSFont::systemFontOfSize_weight(size, symbols::weight(weight));
    let object: &objc2::runtime::AnyObject = &font;
    // SAFETY: The font is what belongs under this name.
    let text = unsafe {
        NSAttributedString::initWithString_attributes(
            NSAttributedString::alloc(),
            &NSString::from_str(line["text"].as_str().unwrap_or_default()),
            Some(&NSDictionary::from_slices(
                &[NSFontAttributeName],
                &[object],
            )),
        )
    };
    let own = text.size();
    let away = line["width"].as_f64().unwrap_or_default() - own.width;
    line["appkit"] = json!([own.width, own.height]);
    line["appkit font"] = json!(font.fontName().to_string());
    line["difference"] = json!((away * 1000.0).round() / 1000.0);
    line
}

/// Photographs the same words from the page and from AppKit, and asks both for the
/// names of the fonts that they really drew with.
fn sheets(room: &Room, theme: Theme) -> Result<Value, Problem> {
    let words = [TEXTS[0], TEXTS[9]];
    let lines: Vec<_> = places(&words)
        .map(|(text, size, weight, place)| json!([text, size, weight, place]))
        .collect();
    let dark = theme == Theme::Dark;
    let (ground, ink) = if dark {
        ("#1e1e1e", "#fff")
    } else {
        ("#fff", "#000")
    };
    view::ask(
        room,
        &format!(
            r#"document.documentElement.style.colorScheme = "{0}";
            document.body.style.cssText = "margin:0;background:{ground};color:{ink}";
            document.body.replaceChildren(...{1}.map(([text, size, weight, [x, y]]) => {{
              const line = document.createElement("span");
              line.style.cssText = `position:absolute;white-space:pre;left:${{x}}px;top:${{y}}px;font:${{weight}} ${{size}}px system-ui`;
              line.textContent = text;
              return line;
            }})), true"#,
            word(theme),
            Value::Array(lines),
        ),
    )?;
    view::settle(room)?;
    std::thread::sleep(Duration::from_millis(700));
    let place = room.main(|mtm| view::with(mtm, |window, _| inner(mtm, window)))?;
    room.photo(
        place,
        &room.folder.join(format!("text-page-{}.png", word(theme))),
    )?;

    let (sender, printed) = mpsc::channel();
    room.main(move |mtm| {
        let done = RcBlock::new(move |data: *mut NSData, _: *mut NSError| {
            // SAFETY: WebKit gives a document or nothing.
            let faces = unsafe { data.as_ref() }.map(|data| faces(&data.to_vec()));
            let _ = sender.send(faces);
        });
        if let Some(web) = view::webkit(mtm) {
            // SAFETY: WebKit calls the block once, on this thread.
            unsafe { web.createPDFWithConfiguration_completionHandler(None, &done) };
        }
    })?;
    let from_page = printed.recv_timeout(Duration::from_secs(20)).ok().flatten();

    let from_appkit = room.main(move |mtm| {
        view::with(mtm, |window, _| {
            window.setAppearance(system::appearance(theme).as_deref());
            let words = [TEXTS[0], TEXTS[9]];
            let sheet = native::sheet(mtm, &words, SHEET);
            let all = CGRect::new(CGPoint::new(0.0, 0.0), SHEET);
            let faces = faces(&sheet.dataWithPDFInsideRect(all).to_vec());
            let content = window.contentView();
            if let Some(content) = &content {
                window.setBackgroundColor(Some(&objc2_app_kit::NSColor::textBackgroundColor()));
                for view in content.subviews().iter() {
                    view.setHidden(true);
                }
                content.addSubview(&sheet);
            }
            faces
        })
    })?;
    std::thread::sleep(Duration::from_millis(700));
    room.photo(
        place,
        &room.folder.join(format!("text-appkit-{}.png", word(theme))),
    )?;
    room.main(|mtm| {
        view::with(mtm, |window, _| {
            let views = window.contentView().map(|content| content.subviews());
            for view in views.iter().flat_map(|views| views.iter()) {
                if view.isHidden() {
                    view.setHidden(false);
                } else {
                    view.removeFromSuperview();
                }
            }
        })
    })?;
    Ok(json!({ "theme": word(theme), "page": from_page, "appkit": from_appkit }))
}

/// The window without what is around it.
fn inner(mtm: MainThreadMarker, window: &objc2_app_kit::NSWindow) -> CGRect {
    let outside = system::place(mtm, window);
    let more = super::picture::AROUND;
    CGRect::new(
        CGPoint::new(outside.origin.x + more, outside.origin.y + more),
        window.frame().size,
    )
}

/// The names of the fonts in a PDF document, without the letters that mark a part
/// of a font.
fn faces(pdf: &[u8]) -> Vec<String> {
    let words = String::from_utf8_lossy(pdf);
    let mut found: Vec<_> = words
        .split("/BaseFont")
        .skip(1)
        .filter_map(|rest| {
            let name = rest.trim_start().strip_prefix('/')?;
            let end = name.find(|one: char| one.is_whitespace() || "/>[]".contains(one))?;
            let name = &name[..end];
            Some(
                name.split_once('+')
                    .map_or(name, |(_, name)| name)
                    .to_owned(),
            )
        })
        .collect();
    found.sort();
    found.dedup();
    found
}

/// How long 100 symbols take from a page: the question, the drawing and the way back.
pub fn time_symbols(room: &Room, names: &[String]) -> Result<Value, Problem> {
    let page = Page {
        pages: room.folder.clone(),
        style: None,
        script: None,
        address: "-/empty".into(),
        size: CGSize::new(400.0, 300.0),
        framed: false,
    };
    room.main(move |mtm| view::open(mtm, &page).map(|_| ()))??;
    view::settle(room)?;
    let asked = json!(names);
    let times = view::work(
        room,
        &format!(
            r#"(async () => {{
              const times = [];
              for (const size of [16, 16, 18, 15]) {{
                const start = performance.now();
                const answers = await camera.ask({asked}.map((name) => ({{ name, size, weight: 400, scale: "medium", pixels: devicePixelRatio }})));
                times.push({{ size, ms: performance.now() - start, there: answers.filter(({{ state }}) => state === "there").length }});
              }}
              return times;
            }})()"#
        ),
    )?;
    room.main(view::close)?;
    Ok(times)
}
