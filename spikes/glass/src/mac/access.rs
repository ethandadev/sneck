//! What an app tells assistive technology about its windows: every part with its
//! place on the screen, its words and the font they are set in.

use std::ffi::c_void;
use std::ptr::{self, NonNull};

use objc2::rc::Retained;
use objc2_application_services::{AXError, AXIsProcessTrusted, AXUIElement, AXValue, AXValueType};
use objc2_core_foundation::{
    CFArray, CFBoolean, CFRange, CFRetained, CFString, CFType, CGPoint, CGRect, CGSize,
};
use objc2_core_graphics::{CGWindowListCopyWindowInfo, CGWindowListOption};
use objc2_foundation::{
    NSArray, NSAttributedString, NSDictionary, NSNumber, NSObject, NSRange, NSString,
};
use serde_json::{Map, Value, json};

/// Enough for a window, and an end for a list that has none.
const MOST: usize = 2500;

pub fn is_allowed() -> bool {
    // SAFETY: A plain question.
    unsafe { AXIsProcessTrusted() }
}

pub struct Part(CFRetained<AXUIElement>);

impl Part {
    pub fn app(process: i32) -> Self {
        // SAFETY: Any number is fine. One of no process gives a part that says nothing.
        let app = unsafe { AXUIElement::new_application(process) };
        // SAFETY: An app that hangs must not stop the photographer.
        unsafe { app.set_messaging_timeout(2.0) };
        Self(app)
    }

    fn get(&self, name: &str) -> Option<CFRetained<CFType>> {
        let mut value: *const CFType = ptr::null();
        // SAFETY: The place for the answer is there for the whole call.
        let done = unsafe {
            self.0
                .copy_attribute_value(&CFString::from_str(name), NonNull::from(&mut value))
        };
        if done != AXError::Success {
            return None;
        }
        // SAFETY: A function with "Copy" in its name gives its answer away.
        NonNull::new(value.cast_mut()).map(|value| unsafe { CFRetained::from_raw(value) })
    }

    pub fn text(&self, name: &str) -> Option<String> {
        let value = self.get(name)?;
        value
            .downcast_ref::<CFString>()
            .map(ToString::to_string)
            .filter(|text| !text.is_empty())
    }

    fn yes(&self, name: &str) -> bool {
        self.get(name)
            .and_then(|value| value.downcast_ref::<CFBoolean>().map(CFBoolean::as_bool))
            .unwrap_or(false)
    }

    pub fn parts(&self, name: &str) -> Vec<Self> {
        let Some(list) = self
            .get(name)
            .and_then(|value| value.downcast::<CFArray>().ok())
        else {
            return Vec::new();
        };
        // SAFETY: Under these names there are only lists of parts.
        let list = unsafe { CFRetained::cast_unchecked::<CFArray<AXUIElement>>(list) };
        list.iter().map(Self).collect()
    }

    /// Where it is, in points from the upper left corner of the first screen.
    pub fn place(&self) -> Option<CGRect> {
        let mut origin = CGPoint::new(0.0, 0.0);
        let mut size = CGSize::new(0.0, 0.0);
        let read = |name: &str, kind: AXValueType, to: NonNull<c_void>| {
            self.get(name)
                .and_then(|value| value.downcast::<AXValue>().ok())
                // SAFETY: There is room for a value of this kind.
                .is_some_and(|value| unsafe { value.value(kind, to) })
        };
        let there = read(
            "AXPosition",
            AXValueType::CGPoint,
            NonNull::from(&mut origin).cast(),
        ) && read(
            "AXSize",
            AXValueType::CGSize,
            NonNull::from(&mut size).cast(),
        );
        there.then(|| CGRect::new(origin, size))
    }

    pub fn act(&self, name: &str) -> bool {
        // SAFETY: A part that cannot do it says so.
        unsafe { self.0.perform_action(&CFString::from_str(name)) == AXError::Success }
    }

    /// The font and the color of the words, which only parts with text know.
    fn font(&self) -> Option<Value> {
        let words = self.text("AXValue")?;
        let all = CFRange {
            location: 0,
            length: words.encode_utf16().count().min(200) as isize,
        };
        // SAFETY: The value is a range and is copied.
        let all = unsafe { AXValue::new(AXValueType::CFRange, NonNull::from(&all).cast()) }?;
        let mut value: *const CFType = ptr::null();
        // SAFETY: The question takes a range, and the place for the answer is there.
        let done = unsafe {
            self.0.copy_parameterized_attribute_value(
                &CFString::from_str("AXAttributedStringForRange"),
                &all,
                NonNull::from(&mut value),
            )
        };
        if done != AXError::Success || value.is_null() {
            return None;
        }
        // SAFETY: The answer belongs to us, and text with attributes is the same thing
        // in both frameworks.
        let text = unsafe { Retained::from_raw(value.cast_mut().cast::<NSAttributedString>()) }?;
        if text.length() == 0 {
            return None;
        }
        // SAFETY: The first letter is there, and nobody asks for the range.
        let first = unsafe { text.attributesAtIndex_effectiveRange(0, ptr::null_mut::<NSRange>()) };
        let mut found = Map::new();
        for key in first.keys() {
            let Some(value) = first.objectForKey(&key) else {
                continue;
            };
            let name = key.to_string();
            let value = value
                .downcast_ref::<NSDictionary>()
                .map_or_else(|| json!(format!("{value:?}")), dictionary);
            found.insert(name, value);
        }
        Some(Value::Object(found))
    }

    /// This part and everything in it.
    pub fn tree(&self) -> Value {
        let mut left = MOST;
        self.branch(&mut left, 0)
    }

    fn branch(&self, left: &mut usize, deep: usize) -> Value {
        *left = left.saturating_sub(1);
        let mut one = Map::new();
        let mut put = |key: &str, value: Option<Value>| {
            if let Some(value) = value {
                one.insert(key.to_owned(), value);
            }
        };
        let role = self.text("AXRole");
        put("role", role.clone().map(Value::from));
        for (key, name) in [
            ("kind", "AXSubrole"),
            ("name", "AXTitle"),
            ("says", "AXDescription"),
            ("id", "AXIdentifier"),
            ("value", "AXValue"),
            ("empty", "AXPlaceholderValue"),
            ("key", "AXMenuItemCmdChar"),
        ] {
            put(key, self.text(name).map(Value::from));
        }
        put("place", self.place().map(|place| json!(points(place))));
        for (key, name) in [("selected", "AXSelected"), ("focused", "AXFocused")] {
            put(key, self.yes(name).then_some(Value::Bool(true)));
        }
        if matches!(
            role.as_deref(),
            Some("AXStaticText" | "AXTextField" | "AXTextArea")
        ) {
            put("font", self.font());
        }
        let inside = if deep < 60 {
            self.parts("AXChildren")
        } else {
            Vec::new()
        };
        let mut all = Vec::new();
        for part in inside {
            if *left == 0 {
                break;
            }
            all.push(part.branch(left, deep + 1));
        }
        put("parts", (!all.is_empty()).then_some(Value::Array(all)));
        Value::Object(one)
    }

    /// The first part inside this one that fits.
    pub fn find(&self, fits: &dyn Fn(&Self) -> bool) -> Option<Self> {
        self.look(fits, &mut 4000)
    }

    fn look(&self, fits: &dyn Fn(&Self) -> bool, left: &mut usize) -> Option<Self> {
        for part in self.parts("AXChildren") {
            if *left == 0 {
                return None;
            }
            *left -= 1;
            if fits(&part) {
                return Some(part);
            }
            if let Some(found) = part.look(fits, left) {
                return Some(found);
            }
        }
        None
    }

    /// Whether these are its words, in whichever field an app writes them.
    pub fn is_called(&self, words: &str) -> bool {
        ["AXTitle", "AXValue", "AXDescription", "AXFilename"]
            .iter()
            .any(|name| self.text(name).is_some_and(|text| text == words))
    }
}

pub fn points(CGRect { origin, size }: CGRect) -> [f64; 4] {
    [origin.x, origin.y, size.width, size.height]
}

fn dictionary(from: &NSDictionary) -> Value {
    let mut to = Map::new();
    let keys: Retained<NSArray> = from.allKeys();
    for key in keys.iter() {
        let Some(name) = key.downcast_ref::<NSString>() else {
            continue;
        };
        let Some(value) = from.objectForKey(&key) else {
            continue;
        };
        to.insert(name.to_string(), plain(&value));
    }
    Value::Object(to)
}

fn plain(value: &objc2::runtime::AnyObject) -> Value {
    let Some(value) = value.downcast_ref::<NSObject>() else {
        return Value::Null;
    };
    if let Some(text) = value.downcast_ref::<NSString>() {
        return json!(text.to_string());
    }
    if let Some(number) = value.downcast_ref::<NSNumber>() {
        return json!(number.doubleValue());
    }
    json!(format!("{value:?}"))
}

/// Every window on the screen from the front to the back: whose it is, its layer
/// and its place.
pub fn windows() -> Value {
    let Some(list) = CGWindowListCopyWindowInfo(CGWindowListOption::OptionOnScreenOnly, 0) else {
        return Value::Null;
    };
    // SAFETY: The system gives a list of dictionaries with texts as keys, and both
    // frameworks have the same lists.
    let list = unsafe { Retained::cast_unchecked::<NSArray<NSDictionary>>(CFRetained::into(list)) };
    list.iter()
        .map(|window| {
            let all = dictionary(&window);
            let place = window
                .objectForKey(&NSString::from_str("kCGWindowBounds"))
                .and_then(|place| place.downcast::<NSDictionary>().ok())
                .map(|place| dictionary(&place))
                .unwrap_or_default();
            json!({
                "app": all["kCGWindowOwnerName"],
                "process": all["kCGWindowOwnerPID"],
                "layer": all["kCGWindowLayer"],
                "alpha": all["kCGWindowAlpha"],
                "place": [place["X"], place["Y"], place["Width"], place["Height"]],
            })
        })
        .collect()
}
