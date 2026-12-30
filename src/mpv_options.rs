//! The `[mpv_options]` of settings.toml: the options of mpv's own that you
//! may set for its window. A list of tuitube's, each value checked: none of
//! them can run a program or a script, read a file, reach the network or
//! change how tuitube controls mpv, so what tuitube promises about mpv holds
//! whatever is set here.

use crate::video::one_line;

/// What an option takes.
#[derive(Clone, Copy)]
enum Takes {
    /// `true` or `false`.
    Flag,
    /// A window's size: `W`, `WxH` or `xH`, in pixels or percent.
    Size,
    /// A window's size and place: `WxH+X+Y`, any part left out, or `X:Y`.
    Geometry,
    /// A whole number, this at most.
    Whole(i64),
    /// A number from 0 to this.
    Number(f64),
    /// One of these words.
    Word(&'static [&'static str]),
}

/// Named as mpv names them. Adding one: only if no value it takes breaks
/// what this file's first lines say.
const OPTIONS: [(&str, Takes); 12] = [
    ("geometry", Takes::Geometry),
    ("autofit", Takes::Size),
    ("autofit-larger", Takes::Size),
    ("autofit-smaller", Takes::Size),
    ("fullscreen", Takes::Flag),
    ("window-maximized", Takes::Flag),
    ("ontop", Takes::Flag),
    ("border", Takes::Flag),
    ("keepaspect-window", Takes::Flag),
    ("osd-level", Takes::Whole(3)),
    ("sub-scale", Takes::Number(10.0)),
    ("hwdec", Takes::Word(&HWDEC)),
];

const HWDEC: [&str; 14] = [
    "no",
    "auto",
    "auto-safe",
    "auto-copy",
    "auto-copy-safe",
    "videotoolbox",
    "videotoolbox-copy",
    "vaapi",
    "vaapi-copy",
    "nvdec",
    "nvdec-copy",
    "vulkan",
    "d3d11va",
    "d3d11va-copy",
];

/// An option and its value, as mpv reads them.
pub type Set = (&'static str, String);

/// The options `table` sets, and what in it isn't one of [`OPTIONS`] or
/// doesn't fit it, to be reported (those are left out).
pub fn read(table: &toml::Table) -> (Vec<Set>, Vec<String>) {
    let (mut set, mut wrong) = (Vec::new(), Vec::new());
    for (name, value) in table {
        let shown = one_line(name, 40);
        match OPTIONS.iter().find(|(option, _)| option == name) {
            Some((option, takes)) => match takes.read(value) {
                Some(value) => set.push((*option, value)),
                None => wrong.push(format!("the value of the mpv option “{shown}”")),
            },
            None => wrong.push(format!("the mpv option “{shown}”")),
        }
    }
    (set, wrong)
}

impl Takes {
    fn read(self, value: &toml::Value) -> Option<String> {
        match self {
            Takes::Flag => value
                .as_bool()
                .map(|on| if on { "yes" } else { "no" }.into()),
            Takes::Size => value.as_str().filter(|s| is_size(s)).map(String::from),
            Takes::Geometry => value.as_str().filter(|s| is_geometry(s)).map(String::from),
            Takes::Whole(most) => value
                .as_integer()
                .filter(|n| (0..=most).contains(n))
                .map(|n| n.to_string()),
            Takes::Number(most) => value
                .as_float()
                .or_else(|| value.as_integer().map(|n| n as f64))
                .filter(|n| (0.0..=most).contains(n))
                .map(|n| n.to_string()),
            Takes::Word(words) => value
                .as_str()
                .filter(|s| words.contains(s))
                .map(String::from),
        }
    }
}

/// `640` or `50%`: mpv takes no more than 100%.
fn is_length(text: &str) -> bool {
    let digits = text.strip_suffix('%').unwrap_or(text);
    (1..=5).contains(&digits.len())
        && digits.bytes().all(|b| b.is_ascii_digit())
        && (digits == text || digits.parse().is_ok_and(|percent: u32| percent <= 100))
}

fn is_size(text: &str) -> bool {
    match text.split_once('x') {
        Some(("", height)) => is_length(height),
        Some((width, height)) => is_length(width) && is_length(height),
        None => is_length(text),
    }
}

fn is_geometry(text: &str) -> bool {
    if let Some((x, y)) = text.split_once(':') {
        return is_length(x) && is_length(y);
    }
    let place = text.find(['+', '-']).unwrap_or(text.len());
    let (size, place) = text.split_at(place);
    match (size, place) {
        ("", "") => false,
        (size, "") => is_size(size),
        ("", place) => is_place(place),
        (size, place) => is_size(size) && is_place(place),
    }
}

/// `+X+Y`, each from the left or top (`+`) or the right or bottom (`-`), and
/// maybe past that edge (`+-10`: in pixels only, as mpv takes it).
fn is_place(text: &str) -> bool {
    let offset = |text: &str| -> Option<usize> {
        let from = text.strip_prefix(['+', '-'])?;
        let number = from.strip_prefix('-').unwrap_or(from);
        let end = number.find(['+', '-']).unwrap_or(number.len());
        let past_the_edge = number.len() < from.len();
        let fits = is_length(&number[..end]) && !(past_the_edge && number[..end].ends_with('%'));
        fits.then(|| text.len() - number.len() + end)
    };
    offset(text).is_some_and(|end| offset(&text[end..]) == Some(text.len() - end))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_text(text: &str) -> (Vec<Set>, Vec<String>) {
        read(&toml::from_str(text).unwrap())
    }

    #[test]
    fn options_are_read_as_mpv_takes_them() {
        let (set, wrong) = read_text(
            "geometry = \"50%x50%+10-10\"\nfullscreen = true\nborder = false\nosd-level = 0\nsub-scale = 1.5\nhwdec = \"no\"",
        );
        assert!(wrong.is_empty(), "{wrong:?}");
        let value = |name: &str| set.iter().find(|(n, _)| *n == name).unwrap().1.as_str();
        assert_eq!(value("geometry"), "50%x50%+10-10");
        assert_eq!(value("fullscreen"), "yes");
        assert_eq!(value("border"), "no");
        assert_eq!(value("osd-level"), "0");
        assert_eq!(value("sub-scale"), "1.5");
        assert_eq!(value("hwdec"), "no");
    }

    #[test]
    fn what_could_undo_tuitubes_own_options_is_left_out_and_said() {
        for name in [
            "script",
            "scripts",
            "load-scripts",
            "config",
            "include",
            "input-ipc-server",
            "input-conf",
            "tls-verify",
            "ytdl",
            "profile",
            "stream-record",
            "log-file",
            "vf",
            "Geometry",
            "--fullscreen",
        ] {
            let (set, wrong) = read_text(&format!("\"{name}\" = \"yes\""));
            assert!(set.is_empty(), "{name}");
            assert_eq!(wrong, [format!("the mpv option “{name}”")]);
        }
    }

    #[test]
    fn a_value_that_doesnt_fit_is_left_out_and_said() {
        for text in [
            "geometry = \"\"",
            "geometry = \"big\"",
            "geometry = \"10x10+5\"",
            "geometry = \"+5+5+5\"",
            "geometry = \"150%x150%\"",
            "geometry = \"+150%+10\"",
            "geometry = \"+-5%+10\"",
            "geometry = \"--5%-5\"",
            "geometry = \"++5+5\"",
            "autofit = \"101%\"",
            "geometry = \"640x480 --script=x\"",
            "geometry = 640",
            "autofit = \"640x480+1+1\"",
            "autofit = \"%\"",
            "fullscreen = \"yes\"",
            "osd-level = 4",
            "sub-scale = -1",
            "sub-scale = nan",
            "hwdec = \"help\"",
        ] {
            let (set, wrong) = read_text(text);
            assert!(set.is_empty() && wrong.len() == 1, "{text}: {set:?}");
        }
        for geometry in [
            "640",
            "640x480",
            "x480",
            "50%",
            "+0+0",
            "-0-0",
            "+-5+10%",
            "--5--5",
            "0:0",
            "50%:50%",
            "100%x100%",
        ] {
            assert!(is_geometry(geometry), "{geometry}");
        }
    }

    /// The names and the forms of value are mpv's: over the socket, one it
    /// doesn't take is an error tuitube ignores, and on Windows mpv wouldn't
    /// start. Not the words of `hwdec`, which mpv takes whatever they are
    /// (decoding without the graphics chip if it doesn't know one).
    #[test]
    #[ignore = "runs mpv"]
    fn live_mpv_takes_every_option_offered() {
        let tools = crate::tools::Tools::find(None, None, None);
        let mpv = tools.mpv.clone().expect("mpv is installed");
        for (name, takes) in OPTIONS {
            let values: Vec<String> = match takes {
                Takes::Flag => vec!["yes".into(), "no".into()],
                Takes::Size => ["640", "50%x50%", "x480"].map(String::from).into(),
                Takes::Geometry => ["640", "x480", "50%x50%+10-10", "+-5+10%", "50%:50%"]
                    .map(String::from)
                    .into(),
                Takes::Whole(most) => vec!["0".into(), most.to_string()],
                Takes::Number(most) => vec!["0".into(), "1.5".into(), most.to_string()],
                Takes::Word(words) => words.iter().map(|word| word.to_string()).collect(),
            };
            for value in values {
                let option = format!("--{name}={value}");
                assert!(crate::tools::mpv_takes(&tools, &mpv, &option), "{option}");
            }
        }
    }
}
