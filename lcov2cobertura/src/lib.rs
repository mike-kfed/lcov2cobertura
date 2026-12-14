//! Library to convert lcov data to cobertura XML files
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fmt::Write as _,
    io::{BufRead, Cursor, Lines, Write},
    path::Path,
};

use quick_xml::{
    events::{BytesEnd, BytesStart, BytesText, Event},
    writer::Writer,
};

mod cobertura_split;
mod demangle;
mod tests;

#[allow(deprecated)]
pub use cobertura_split::{cobertura_xml_split, corbertura_xml_split};
pub use demangle::{CppDemangler, Demangler, NullDemangler, RustDemangler};

#[allow(clippy::cast_precision_loss)]
fn rate(a: usize, b: usize) -> f64 {
    if a == 0 { 0. } else { b as f64 / a as f64 }
}

/// Summary of coverage info
#[derive(Debug, Default, Clone)]
struct Summary {
    lines_total: usize,
    lines_covered: usize,
    branches_total: usize,
    branches_covered: usize,
}

impl Summary {
    fn branch_rate(&self) -> f64 {
        rate(self.branches_total, self.branches_covered)
    }
    fn line_rate(&self) -> f64 {
        rate(self.lines_total, self.lines_covered)
    }
}

impl std::ops::Add for Summary {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            lines_total: self.lines_total + other.lines_total,
            lines_covered: self.lines_covered + other.lines_covered,
            branches_total: self.branches_total + other.branches_total,
            branches_covered: self.branches_covered + other.branches_covered,
        }
    }
}

impl std::iter::Sum<Self> for Summary {
    fn sum<I>(iter: I) -> Self
    where
        I: Iterator<Item = Self>,
    {
        iter.fold(Self::default(), |a, b| a + b)
    }
}

trait CompSummary {
    fn summary(&self) -> Summary;
}

/// Package data of coverage info
#[derive(Debug, Default)]
struct Package {
    classes: BTreeMap<String, Class>,
}

impl Package {
    fn insert_class(&mut self, relative_file_name: &str) -> Option<Class> {
        let class = Class::from_fn(relative_file_name);
        self.classes.insert(relative_file_name.to_owned(), class)
    }
}

impl CompSummary for Package {
    fn summary(&self) -> Summary {
        let mut summary = Summary::default();
        for class in self.classes.values() {
            summary.lines_total += class.lines.len();
            summary.lines_covered += class.lines_covered;
            for branch in class.lines.values() {
                summary.branches_total += branch.branches_total;
                summary.branches_covered += branch.branches_covered;
            }
        }
        summary
    }
}

#[derive(Debug, Default, PartialEq)]
struct FunctionHit {
    line_number: Option<usize>,
    hits: usize,
}

/// Class data of coverage info
#[derive(Debug, Default)]
struct Class {
    name: String,
    lines: HashMap<usize, Branch>,
    methods: BTreeMap<String, FunctionHit>, // for deterministic sorted XML
    lines_covered: usize,
}

impl Class {
    fn from_fn(relative_file_name: &str) -> Self {
        let elems = relative_file_name
            .split(std::path::MAIN_SEPARATOR)
            .collect::<Vec<&str>>();
        let name = elems.join(".");
        Self {
            name,
            ..Self::default()
        }
    }
}

impl CompSummary for Class {
    fn summary(&self) -> Summary {
        let lines_total = self.lines.len();
        let lines_covered = self.lines_covered;
        let branches_total = self.lines.values().map(|b| b.branches_total).sum::<usize>();
        let branches_covered = self
            .lines
            .values()
            .map(|b| b.branches_covered)
            .sum::<usize>();

        Summary {
            lines_total,
            lines_covered,
            branches_total,
            branches_covered,
        }
    }
}

/// Branch data of coverage info
#[derive(Debug, Default)]
struct Branch {
    #[allow(clippy::struct_field_names)]
    branch: bool,
    branches_total: usize,
    branches_covered: usize,
    hits: usize,
}

/// Coverage information collected while parsing
#[derive(Debug, Default)]
pub struct CoverageData {
    packages: BTreeMap<String, Package>,
    base_dir: String,
}

impl CompSummary for CoverageData {
    fn summary(&self) -> Summary {
        self.packages.values().map(CompSummary::summary).sum()
    }
}

// Safety: using lots of unwraps on HashMap entries, should be safe because only internal use
// based on already parsed data which should have integrity. Malformed LCOV files might cause a
// panic though.
#[allow(clippy::unwrap_used)]
impl CoverageData {
    fn update_line_hits(
        &mut self,
        package_name: &str,
        relative_file_name: &str,
        line_number: usize,
        line_hits: usize,
    ) {
        // avoid allocation if entry exists
        if let Some(class) = self
            .packages
            .get_mut(package_name)
            .unwrap()
            .classes
            .get_mut(relative_file_name)
        {
            class.lines.entry(line_number).or_default().hits = line_hits;
        } else {
            self.packages
                .get_mut(package_name)
                .unwrap()
                .classes
                .entry(relative_file_name.to_owned())
                .or_insert_with(|| Class::from_fn(relative_file_name))
                .lines
                .entry(line_number)
                .or_default()
                .hits = line_hits;
        }
    }

    fn inc_branches(
        &mut self,
        package_name: &str,
        class_name: &str,
        line_number: usize,
        branch_hits: usize,
    ) {
        let branch = self
            .packages
            .get_mut(package_name)
            .unwrap()
            .classes
            .get_mut(class_name)
            .unwrap()
            .lines
            .entry(line_number)
            .or_default();
        branch.branch = true;
        branch.branches_total += 1;
        if branch_hits > 0 {
            branch.branches_covered += 1;
        }
    }

    fn insert_method(
        &mut self,
        package_name: &str,
        class_name: &str,
        method_name: &str,
        method_line: usize,
    ) {
        let methods = &mut self
            .packages
            .get_mut(package_name)
            .unwrap()
            .classes
            .get_mut(class_name)
            .unwrap()
            .methods;
        if let Some(hit) = methods.get_mut(method_name) {
            if hit.line_number.is_none() {
                hit.line_number = Some(method_line);
            }
        } else {
            methods.insert(
                method_name.to_owned(),
                FunctionHit {
                    line_number: Some(method_line),
                    hits: 0,
                },
            );
        }
    }

    fn update_method_hits(
        &mut self,
        package_name: &str,
        class_name: &str,
        method_name: &str,
        method_hits: usize,
    ) {
        let methods = &mut self
            .packages
            .get_mut(package_name)
            .unwrap()
            .classes
            .get_mut(class_name)
            .unwrap()
            .methods;
        // avoid allocation if entry exists
        if let Some(hit) = methods.get_mut(method_name) {
            hit.hits = method_hits;
        } else {
            methods.insert(
                method_name.to_owned(),
                FunctionHit {
                    line_number: None,
                    hits: method_hits,
                },
            );
        }
    }

    fn inc_lines_covered(&mut self, package_name: &str, class_name: &str) {
        self.packages
            .get_mut(package_name)
            .unwrap()
            .classes
            .get_mut(class_name)
            .unwrap()
            .lines_covered += 1;
    }
}

/// parses from filename
///
/// # Errors
///
/// Either IO error or errors parsing the lines.
pub fn parse_file<P: AsRef<Path>>(
    filename: P,
    base_dir: P,
    excludes: &[&str],
) -> anyhow::Result<CoverageData> {
    let file = std::fs::File::open(filename)?;
    let lines = std::io::BufReader::new(file).lines();

    parse_lines(lines, base_dir, excludes)
}

/// parses from iterator
///
/// # Errors
///
/// Either IO error or errors parsing the lines.
#[allow(clippy::too_many_lines, reason = "TODO: FIXME")]
pub fn parse_lines<P: AsRef<Path>, B: BufRead>(
    lines: Lines<B>,
    base_dir: P,
    excludes: &[&str],
) -> anyhow::Result<CoverageData> {
    let base_dir: &Path = base_dir.as_ref();
    let mut cov_data = CoverageData {
        base_dir: base_dir
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("base_dir cannot be converted to string"))?
            .to_string(),
        ..Default::default()
    };
    let mut relative_file_name = String::new();
    let mut package_name = String::new();
    // TODO use https://docs.rs/lcov/latest/lcov/ existing parser
    for line in lines {
        let line = line?;
        let mut split = line.splitn(2, ':');
        let (input_type, line) = (split.next(), split.last());

        #[allow(clippy::match_same_arms, reason = "easier to read the doc-strings")]
        match input_type {
            Some("SF") => {
                let file_name = line.ok_or_else(|| anyhow::anyhow!("SF entry has no filename"))?;
                let file_path = Path::new(file_name);
                // TODO: was `relative_file_name = os.path.relpath(file_name, self.base_dir)`
                // does not do the same as strip_prefix, but I am fairly certain it was the idea
                file_path
                    .strip_prefix(base_dir)
                    .unwrap_or(file_path)
                    .to_str()
                    .ok_or_else(|| {
                        anyhow::anyhow!("relative_file_name cannot be converted to string")
                    })?
                    .clone_into(&mut relative_file_name);
                let elems = relative_file_name
                    .split(std::path::MAIN_SEPARATOR)
                    .collect::<Vec<&str>>();
                package_name = elems[..elems.len() - 1].join(".");
                cov_data
                    .packages
                    .entry(package_name.clone())
                    .or_default()
                    .insert_class(&relative_file_name);
            }
            Some("DA") => {
                let mut split = line
                    .ok_or_else(|| anyhow::anyhow!("DA entry has no fields"))?
                    .split(',');
                let (line_number, line_hits) = (split.next(), split.next()); // ignore checksum
                if let (Some(number), Some(hits)) = (line_number, line_hits) {
                    let line_number: usize = number.parse()?;
                    let line_hits = hits.parse::<usize>().unwrap_or(0);
                    cov_data.update_line_hits(
                        &package_name,
                        &relative_file_name,
                        line_number,
                        line_hits,
                    );

                    if line_hits > 0 {
                        cov_data.inc_lines_covered(&package_name, &relative_file_name);
                    }
                }
            }
            Some("BRDA") => {
                if let [line_number, _block_number, _branch_number, branch_hits] = line
                    .ok_or_else(|| anyhow::anyhow!("BRDA entry has no fields"))?
                    .splitn(4, ',')
                    .map(|v| v.parse::<usize>().unwrap_or(0))
                    .collect::<Vec<usize>>()
                    .as_slice()
                {
                    cov_data.inc_branches(
                        &package_name,
                        &relative_file_name,
                        *line_number,
                        *branch_hits,
                    );
                }
            }
            Some("BRF") => {
                // (Branches Found): The total number of conditional branches (e.g., if/else paths, ternary operators, switch cases) detected in that file.
                // Ignored: only useful for statistics not file conversion
            }
            Some("BRH") => {
                // (Branches Hit): The number of those conditional branches that were actually executed at least once during your test run.
                // Ignored: only useful for statistics not file conversion
            }
            Some("FN") => {
                let mut split = line
                    .ok_or_else(|| anyhow::anyhow!("FN without fields"))?
                    .splitn(2, ',');
                let (function_line, function_name) = (split.next(), split.last());
                if let (Some(function_line), Some(function_name)) = (function_line, function_name) {
                    let function_line: usize = function_line.parse()?;
                    cov_data.insert_method(
                        &package_name,
                        &relative_file_name,
                        function_name,
                        function_line,
                    );
                }
            }
            Some("FNDA") => {
                let mut split = line
                    .ok_or_else(|| anyhow::anyhow!("FNDA without fields"))?
                    .splitn(2, ',');
                let (function_hits, function_name) = (split.next(), split.last());
                if let (Some(function_hits), Some(function_name)) = (function_hits, function_name) {
                    let function_hits: usize = function_hits.parse()?;
                    cov_data.update_method_hits(
                        &package_name,
                        &relative_file_name,
                        function_name,
                        function_hits,
                    );
                }
            }
            Some("end_of_record") => {
                relative_file_name.clear();
                package_name.clear();
            }
            Some("FNF") => (), // FIXME in real world data
            Some("FNH") => (), // FIXME in real world data
            Some("LF") => (),  // FIXME in real world data
            Some("LH") => (),  // FIXME in real world data
            Some("TN") => (),  // Is in tests input, does nothing?
            Some("") => (),    // empty line, skip
            Some(it) => anyhow::bail!("unknown type{it:?}"),
            None => anyhow::bail!("no input type for this line"),
        }
    }
    // remove unwanted packages
    let mut to_remove = vec![];
    let excludes: Result<Vec<regex::Regex>, _> =
        excludes.iter().map(|v| regex::Regex::new(v)).collect();
    let excludes = excludes?;
    for pkg_key in cov_data.packages.keys() {
        for re in &excludes {
            if re.is_match(pkg_key) {
                to_remove.push(pkg_key.to_owned());
            }
        }
    }
    for ex in to_remove {
        cov_data.packages.remove(&ex);
    }
    Ok(cov_data)
}

macro_rules! s {
    ( $e:expr ) => {
        $e.to_string().as_str()
    };
}

fn rust_crate_id(symbol: &str) -> Option<u64> {
    if !symbol.trim_start_matches('_').starts_with('R') {
        return None;
    }
    let full_name = rustc_demangle::try_demangle(symbol).ok()?.to_string();
    let (root, _) = full_name.split_once("::")?;
    let (_, id) = root.strip_suffix(']')?.rsplit_once('[')?;
    if (1..=16).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        u64::from_str_radix(id, 16).ok()
    } else {
        None
    }
}

#[derive(Clone, Copy)]
enum SignatureRule {
    NoSuffix,
    CrateId,
    Symbol,
}

fn method_signature_rules<'a>(
    methods: &BTreeMap<String, FunctionHit>,
    names: &'a [String],
    crate_ids: &HashMap<&String, Option<u64>>,
) -> anyhow::Result<HashMap<&'a str, SignatureRule>> {
    let mut rules = HashMap::new();
    for name in names.iter().map(String::as_str) {
        rules
            .entry(name)
            .and_modify(|rule| *rule = SignatureRule::CrateId)
            .or_insert(SignatureRule::NoSuffix);
    }

    let mut seen_ids = HashSet::new();
    let mut label = String::new();
    for (symbol, name) in methods.keys().zip(names.iter().map(String::as_str)) {
        if !matches!(rules[name], SignatureRule::CrateId) {
            continue;
        }
        if let Some(id) = crate_ids[symbol] {
            label.clear();
            write!(label, "{name} [{id:x}]")?;
            if !rules.contains_key(label.as_str()) && seen_ids.insert((name, id)) {
                continue;
            }
        }
        rules.insert(name, SignatureRule::Symbol);
    }
    Ok(rules)
}

fn write_methods<D: for<'a> Demangler<'a, 'a>, W: Write>(
    writer: &mut Writer<W>,
    methods: &BTreeMap<String, FunctionHit>,
    demangler: &mut D,
) -> anyhow::Result<()> {
    let names = methods
        .keys()
        .map(|symbol| demangler.demangle(symbol).map(std::borrow::Cow::into_owned))
        .collect::<std::io::Result<Vec<_>>>()?;
    // Demangle each symbol at most once: cache crate IDs and reuse them below.
    let crate_ids = methods
        .keys()
        .map(|symbol| (symbol, rust_crate_id(symbol)))
        .collect::<HashMap<&String, Option<u64>>>();
    let rules = method_signature_rules(methods, &names, &crate_ids)?;
    // methods
    writer.write_event(Event::Start(BytesStart::new("methods")))?;

    let mut signature = String::new();
    for ((symbol, FunctionHit { line_number, hits }), name) in
        methods.iter().zip(names.iter().map(String::as_str))
    {
        signature.clear();
        match rules[name] {
            SignatureRule::NoSuffix => {}
            SignatureRule::CrateId => {
                let id = crate_ids[symbol].ok_or_else(|| {
                    anyhow::anyhow!("Missing crate ID for validated symbol {symbol}")
                })?;
                write!(signature, " [{id:x}]")?;
            }
            SignatureRule::Symbol => write!(signature, " [{symbol}]")?,
        }

        let mut method = BytesStart::new("method");
        let line_rate = if *hits > 0 { 1. } else { 0. };
        let branch_rate = if *hits > 0 { 1. } else { 0. };
        // Line numbers are supposed to be 1-based, but when unknown
        // we rather keep the method in the output with a meaningless line-number than omitting it.
        let line_number = line_number.unwrap_or(0);
        method.push_attribute(("name", name));
        method.push_attribute(("signature", signature.as_str()));
        method.push_attribute(("complexity", "0"));
        method.push_attribute(("line-rate", s!(line_rate)));
        method.push_attribute(("branch-rate", s!(branch_rate)));
        writer.write_event(Event::Start(method))?;
        // Method lines (always exactly one?)
        writer.write_event(Event::Start(BytesStart::new("lines")))?;

        writer
            .create_element("line")
            .with_attributes([
                ("hits", s!(hits)),
                ("number", s!(line_number)),
                ("branch", "false"),
            ])
            .write_empty()?;

        // close method lines
        writer.write_event(Event::End(BytesEnd::new("lines")))?;

        // close methods
        writer.write_event(Event::End(BytesEnd::new("method")))?;
    }
    writer.write_event(Event::End(BytesEnd::new("methods")))?;
    Ok(())
}

/// Dumps cobertura XML into given Writer object
///
/// Same-class name collisions use crate IDs only if they distinguish every method
/// in the group. Otherwise the group uses original symbols in its signatures.
///
/// # Errors
///
/// IO Error
///
/// # Panics
///
/// unlikely
pub fn dump_xml<D: for<'a> Demangler<'a, 'a>, W: Write>(
    writer: W,
    cov_data: &CoverageData,
    timestamp: u64,
    mut demangler: D,
) -> anyhow::Result<W> {
    let mut writer = Writer::new_with_indent(writer, b' ', 4);

    let mut elem = BytesStart::new("coverage");
    let cdsummary = cov_data.summary();
    elem.push_attribute(("branch-rate", s!(cdsummary.branch_rate())));
    elem.push_attribute(("branches-covered", s!(cdsummary.branches_covered)));
    elem.push_attribute(("branches-valid", s!(cdsummary.branches_total)));
    elem.push_attribute(("complexity", "0"));
    elem.push_attribute(("line-rate", s!(cdsummary.line_rate())));
    elem.push_attribute(("lines-covered", s!(cdsummary.lines_covered)));
    elem.push_attribute(("lines-valid", s!(cdsummary.lines_total)));
    elem.push_attribute(("timestamp", s!(timestamp)));
    elem.push_attribute(("version", "2.0.3"));
    writer.write_event(Event::Start(elem))?;

    // Sources
    writer.write_event(Event::Start(BytesStart::new("sources")))?;

    writer.write_event(Event::Start(BytesStart::new("source")))?;
    writer.write_event(Event::Text(BytesText::new(&cov_data.base_dir)))?;
    writer.write_event(Event::End(BytesEnd::new("source")))?;

    writer.write_event(Event::End(BytesEnd::new("sources")))?;
    // packages
    writer.write_event(Event::Start(BytesStart::new("packages")))?;

    for (pkg_name, package) in &cov_data.packages {
        let mut pkg = BytesStart::new("package");
        let pkg_sum = package.summary();
        pkg.push_attribute(("line-rate", s!(pkg_sum.line_rate())));
        pkg.push_attribute(("branch-rate", s!(pkg_sum.branch_rate())));
        pkg.push_attribute(("name", pkg_name.as_str()));
        pkg.push_attribute(("complexity", "0"));
        writer.write_event(Event::Start(pkg))?;
        // classes
        writer.write_event(Event::Start(BytesStart::new("classes")))?;

        for (class_name, cd) in &package.classes {
            let mut class = BytesStart::new("class");
            let cd_sum = cd.summary();
            class.push_attribute(("branch-rate", s!(cd_sum.branch_rate())));
            class.push_attribute(("complexity", "0"));
            class.push_attribute(("filename", class_name.as_str()));
            class.push_attribute(("line-rate", s!(cd_sum.line_rate())));
            class.push_attribute(("name", cd.name.as_str()));
            writer.write_event(Event::Start(class))?;
            write_methods(&mut writer, &cd.methods, &mut demangler)?;
            // add class lines
            writer.write_event(Event::Start(BytesStart::new("lines")))?;
            let mut line_keys: Vec<usize> = cd.lines.keys().copied().collect();
            line_keys.sort_unstable();
            for line_number in &line_keys {
                #[allow(clippy::unwrap_used, reason = "guaranteed, using sorted keys as input")]
                let cd_line = cd.lines.get(line_number).unwrap();
                let branch = cd_line.branch.to_string();
                let hits = cd_line.hits.to_string();
                let number = line_number.to_string();
                let cond_cov;
                let mut attrs = vec![
                    ("branch", branch.as_str()),
                    ("hits", hits.as_str()),
                    ("number", number.as_str()),
                ];
                if cd_line.branch {
                    let total = cd_line.branches_total;
                    let covered = cd_line.branches_covered;
                    let percentage = covered * 100 / total;
                    cond_cov = format!("{percentage}% ({covered}/{total})");
                    attrs.push(("condition-coverage", cond_cov.as_str()));
                }
                writer
                    .create_element("line")
                    .with_attributes(attrs)
                    .write_empty()?;

                // close class lines
            }
            writer.write_event(Event::End(BytesEnd::new("lines")))?;
            // close class
            writer.write_event(Event::End(BytesEnd::new("class")))?;
        }
        writer.write_event(Event::End(BytesEnd::new("classes")))?;
        // close package
        writer.write_event(Event::End(BytesEnd::new("package")))?;
    }
    demangler.stop()?;
    writer.write_event(Event::End(BytesEnd::new("packages")))?;

    // close coverage
    writer.write_event(Event::End(BytesEnd::new("coverage")))?;

    Ok(writer.into_inner())
}

/// Convenience function to convert coverage data into an XML String
///
/// # Errors
///
/// - UTF-8 conversion
/// - IO Error
pub fn coverage_to_string<D: for<'a> Demangler<'a, 'a>>(
    cov_data: &CoverageData,
    timestamp: u64,
    demangler: D,
) -> anyhow::Result<String> {
    let buffer = Cursor::new(Vec::new());
    let buffer = dump_xml(buffer, cov_data, timestamp, demangler)?;
    let result = buffer.into_inner();
    let mut output = String::with_capacity(result.len() * 3 / 2);
    output.push_str(XML_HEADER);
    output.push_str(std::str::from_utf8(&result)?);
    Ok(output)
}

/// Convenience function to write coverage data to an XML file
///
/// # Errors
///
/// - UTF-8 conversion
/// - IO Error
pub fn coverage_to_file<P: AsRef<Path>, D: for<'a> Demangler<'a, 'a>>(
    filename: P,
    cov_data: &CoverageData,
    timestamp: u64,
    demangler: D,
) -> anyhow::Result<()> {
    let mut buffer = std::fs::File::create(filename)?;
    buffer.write_all(XML_HEADER.as_bytes())?;
    dump_xml(buffer, cov_data, timestamp, demangler)?;
    Ok(())
}

const XML_HEADER: &str = r#"<?xml version="1.0" ?>
<!DOCTYPE coverage SYSTEM "https://cobertura.sourceforge.net/xml/coverage-04.dtd">
"#;
