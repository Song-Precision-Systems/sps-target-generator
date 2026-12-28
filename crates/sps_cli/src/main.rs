//! Renders sheets without the app, so the core can be checked on its own.

use sps_core::model::{Config, Format, Orientation, PaperSize, Style, LARGEST};
use sps_core::sheet;
use sps_core::units::{parse_length, IN};
use std::process::ExitCode;

const HELP: &str = "\
sps-cli calibration [options]    Printable ruler sheet, for checking a printer
sps-cli target --style <name> [options]
                                 A target with its starting settings

  --style <name>       STYLES
  --paper <name>       letter, legal, tabloid, a4, a3, or a size like 9inx12in
  --landscape          Turn the sheet on its side
  --margin <length>    Such as 0.5in or 12mm
  --format <name>      pdf, png or svg; otherwise taken from the file name
  --dpi <number>       PNG resolution, 72 to 1200
  --copies <number>    PDF only
  --save-ink           Targets only: tiny gaps where ink isn't needed
  -o, --out <file>     Where to save";

fn help() -> String {
    let names: Vec<String> = Style::ALL.iter().map(|s| name(*s)).collect();
    let indent = format!(",\n{:23}", "");
    let rows: Vec<String> = names.chunks(4).map(|r| r.join(", ")).collect();
    HELP.replace("STYLES", &rows.join(&indent))
}

/// A style as typed: "tall-target".
fn name(style: Style) -> String {
    style.key().replace('_', "-")
}

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}\n\n{}", help());
            ExitCode::FAILURE
        }
    }
}

fn pick<T: Copy>(all: &[T], key: impl Fn(T) -> String, name: &str) -> Option<T> {
    all.iter()
        .copied()
        .find(|v| key(*v).eq_ignore_ascii_case(name))
}

fn run(args: Vec<String>) -> Result<String, String> {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        return Ok(help());
    }
    let mut args = args.into_iter();
    let target = match args.next().as_deref() {
        Some("calibration") => false,
        Some("target") => true,
        None | Some("help") => return Ok(help()),
        Some(other) => return Err(format!("Unknown command: {other}")),
    };
    let mut style = None;
    let mut paper = Config::default().paper;
    let (mut format, mut out) = (None, None::<String>);
    let (mut dpi, mut copies) = (300u32, 1usize);
    let mut save_ink = false;
    while let Some(flag) = args.next() {
        let mut value = || {
            let v = args.next().filter(|v| !v.starts_with("--"));
            v.ok_or(format!("{flag} needs a value"))
        };
        match flag.as_str() {
            "--style" if target => {
                let v = value()?.replace('_', "-");
                style = Some(pick(Style::ALL, name, &v).ok_or(format!("Unknown style: {v}"))?);
            }
            "--save-ink" if target => save_ink = true,
            "--landscape" => paper.orientation = Orientation::Landscape,
            "--margin" => paper.margin = parse_length(&value()?, IN)?,
            "--format" => {
                let v = value()?;
                let known = pick(Format::ALL, Format::key, &v);
                format = Some(known.ok_or(format!("Unknown format: {v}"))?);
            }
            "--dpi" => {
                dpi = value()?
                    .parse()
                    .ok()
                    .filter(|d| (72..=1200).contains(d))
                    .ok_or("--dpi takes 72 to 1200")?;
            }
            "--copies" => {
                copies = value()?
                    .parse()
                    .ok()
                    .filter(|c| (1..=99).contains(c))
                    .ok_or("--copies takes 1 to 99")?;
            }
            "-o" | "--out" => out = Some(value()?),
            "--paper" => {
                let v = value()?.to_lowercase();
                if let Some(size) =
                    pick(PaperSize::ALL, PaperSize::key, &v).filter(|s| *s != PaperSize::Custom)
                {
                    paper.size = size;
                } else {
                    let (w, h) = v.split_once('x').ok_or(format!("Unknown paper: {v}"))?;
                    paper.size = PaperSize::Custom;
                    (paper.width, paper.height) = (
                        parse_length(w, IN).map_err(|e| format!("--paper {v}: {e}"))?,
                        parse_length(h, IN).map_err(|e| format!("--paper {v}: {e}"))?,
                    );
                    if [paper.width, paper.height]
                        .iter()
                        .any(|s| !(3 * IN..=LARGEST).contains(s))
                    {
                        return Err("Paper must be 3 to 120 in on each side".into());
                    }
                }
            }
            _ => return Err(format!("Unknown option: {flag}")),
        }
    }
    let (w, h) = paper.dims();
    if !(0..=w.min(h) / 4).contains(&paper.margin) {
        return Err("--margin takes 0 to a quarter of the paper's short side".into());
    }
    // "-o sheet.png" says enough.
    let named = out.as_ref().and_then(|o| {
        let ending = std::path::Path::new(o).extension()?.to_str()?;
        pick(Format::ALL, Format::key, ending)
    });
    let format = format.or(named).unwrap_or_default();
    paper.margin = paper.margin / 2 * 2;
    let mut cfg = match (target, style) {
        (true, None) => return Err("target needs --style".into()),
        (_, style) => Config::with_style(style.unwrap_or_default()),
    };
    cfg.paper = paper;
    cfg.export.save_ink = save_ink;
    let pages = if target {
        sheet::build(&cfg, "").pages
    } else {
        sheet::calibration(&cfg).pages
    };
    // A style's starting settings make one page.
    let first = pages.first().ok_or("There is nothing to draw")?;
    let bytes = match format {
        Format::Pdf => sps_export::pdf(&pages, copies)?,
        Format::Png => sps_export::png(first, dpi)?,
        Format::Svg => sps_export::svg(first).into_bytes(),
    };
    let out = out.unwrap_or_else(|| {
        let title = match style {
            Some(s) => s.label().replace(' ', "-"),
            None => "Calibration".into(),
        };
        format!("SPS_{title}.{}", format.key())
    });
    std::fs::write(&out, &bytes).map_err(|e| format!("Could not save {out}: {e}"))?;
    Ok(format!("Saved {out} ({} KB)", bytes.len().div_ceil(1024)))
}

#[cfg(test)]
mod tests {
    use super::run;

    fn call(s: &str) -> Result<String, String> {
        run(s.split_whitespace().map(String::from).collect())
    }

    #[test]
    fn bad_input_is_refused() {
        for bad in [
            "target",
            "target --style nope",
            "target --style",
            "calibration --style blank",
            "calibration --paper b9",
            "calibration --paper 1inx2in",
            "calibration --margin 9in",
            "calibration --dpi 5",
            "calibration --copies 0",
            "calibration --format gif",
            "calibration --out",
            "calibration --out --landscape",
            "calibration --margin -1in",
            "calibration --wat",
            "calibration --save-ink",
        ] {
            assert!(call(bad).is_err(), "{bad}");
        }
        assert!(call("help").is_ok());
        assert_eq!(call("target --help"), call("help"));
    }

    #[test]
    fn every_style_is_saved_by_name() {
        let dir = std::env::temp_dir().join(format!("sps-cli-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for &style in super::Style::ALL {
            let name = super::name(style);
            assert!(super::help().contains(&name));
            let out = dir.join(format!("{name}.pdf"));
            call(&format!("target --style {name} -o {}", out.display())).unwrap();
            assert!(std::fs::read(&out).unwrap().starts_with(b"%PDF"));
        }
        let out = dir.join("sheet.svg");
        call(&format!("target --style blank -o {}", out.display())).unwrap();
        assert!(std::fs::read(&out).unwrap().starts_with(b"<svg"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
