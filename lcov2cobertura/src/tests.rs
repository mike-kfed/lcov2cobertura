#![allow(clippy::unwrap_used, reason = "if tests panic we see it on CI")]

#[cfg(test)]
use super::*;

// TODO follow https://github.com/eriwen/lcov-to-cobertura-xml/blob/master/test/test_lcov_cobertura.py
#[allow(clippy::float_cmp, reason = "works")]
#[test]
fn test_parse() {
    let lcov = r"
SF:foo/file.ext
DA:1,1
DA:2,0
BRDA:1,1,1,1
BRDA:1,1,2,0
end_of_record
";
    let result = parse_lines(lcov.as_bytes().lines(), "", &[]).unwrap();

    assert!(result.packages.contains_key("foo"));
    let foo = result.packages.get("foo").unwrap();
    assert!(foo.classes.contains_key("foo/file.ext"));
    let foo_summary = foo.summary();
    assert_eq!(foo_summary.branches_covered, 1);
    assert_eq!(foo_summary.branches_total, 2);
    assert_eq!(foo_summary.branch_rate(), 0.5);
    assert_eq!(foo_summary.line_rate(), 0.5);
    assert_eq!(foo_summary.lines_covered, 1);
    assert_eq!(foo_summary.lines_total, 2);
    let class = foo.classes.get("foo/file.ext").unwrap();
    let class_summary = class.summary();
    assert_eq!(class_summary.branches_covered, 1);
    assert_eq!(class_summary.branches_total, 2);
    assert!(class.methods.is_empty());
}

#[allow(clippy::float_cmp, reason = "works")]
#[test]
fn test_parse_with_functions() {
    let lcov = "TN:\nSF:foo/file.ext\nDA:1,1\nDA:2,0\nFN:1,(anonymous_1)\nFN:2,namedFn\nFNDA:1,(anonymous_1)\nend_of_record\n";
    let result = parse_lines(lcov.as_bytes().lines(), "", &[]).unwrap();
    let foo = result.packages.get("foo").unwrap();
    let class = foo.classes.get("foo/file.ext").unwrap();
    let foo_summary = foo.summary();
    assert_eq!(foo_summary.line_rate(), 0.5);
    assert_eq!(foo_summary.lines_covered, 1);
    assert_eq!(foo_summary.lines_total, 2);
    assert_eq!(
        class.methods.get("(anonymous_1)"),
        Some(&FunctionHit {
            line_number: Some(1),
            hits: 1
        })
    );
    assert_eq!(
        class.methods.get("namedFn"),
        Some(&FunctionHit {
            line_number: Some(2),
            hits: 0
        })
    );
}

#[test]
fn test_parse_with_checksum() {
    let lcov = "SF:foo/file.ext\nDA:1,1,dummychecksum\nDA:2,0,dummychecksum\nBRDA:1,1,1,1\nBRDA:1,1,2,0\nend_of_record\n";
    let result = parse_lines(lcov.as_bytes().lines(), "", &[]).unwrap();
    let foo = result.packages.get("foo").unwrap();
    let foo_summary = foo.summary();
    assert_eq!(foo_summary.branches_covered, 1);
    assert_eq!(foo_summary.branches_total, 2);
    assert_eq!(foo_summary.lines_covered, 1);
    assert_eq!(foo_summary.lines_total, 2);
    let class = foo.classes.get("foo/file.ext").unwrap();
    let class_summary = class.summary();
    assert_eq!(class_summary.branches_covered, 1);
    assert_eq!(class_summary.branches_total, 2);
    assert!(class.methods.is_empty());
}

#[test]
fn test_exclude_package() {
    let lcov = "SF:foo/file.ext\nDA:1,1\nDA:2,0\nend_of_record\nSF:bar/file.ext\nDA:1,1\nDA:2,1\nend_of_record\n";
    let excludes = &["foo"];
    let result = parse_lines(lcov.as_bytes().lines(), "", excludes).unwrap();
    assert!(result.packages.contains_key("bar"));
    assert!(!result.packages.contains_key("foo"));
    // test regex support
    let excludes = &["(foo|bar)"];
    let result = parse_lines(lcov.as_bytes().lines(), "", excludes).unwrap();
    assert!(!result.packages.contains_key("bar"));
    assert!(!result.packages.contains_key("foo"));
}

#[test]
fn test_method_name_with_comma() {
    let lcov = "TN:\nSF:foo/file.ext\nDA:1,1\nDA:2,0\nFN:1,(anonymous_1<foo, bar>)\nFN:2,namedFn\nFNDA:1,(anonymous_1<foo, bar>)\nend_of_record\n";
    let result = parse_lines(lcov.as_bytes().lines(), "", &[]).unwrap();
    let foo = result.packages.get("foo").unwrap();
    let class = foo.classes.get("foo/file.ext").unwrap();
    assert!(class.methods.contains_key("namedFn"));
    assert!(class.methods.contains_key("(anonymous_1<foo, bar>)"));
}

#[test]
fn test_treat_non_integer_line_execution_count_as_zero() {
    let lcov = "SF:foo/file.ext\nDA:1,=====\nDA:2,2\nBRDA:1,1,1,1\nBRDA:1,1,2,0\nend_of_record\n";
    let result = parse_lines(lcov.as_bytes().lines(), "", &[]).unwrap();
    let foo = result.packages.get("foo").unwrap();
    let foo_summary = foo.summary();
    assert_eq!(foo_summary.lines_covered, 1);
    assert_eq!(foo_summary.lines_total, 2);
}

#[test]
fn test_generate_cobertura_xml() {
    let lcov = "TN:\nSF:foo/file.ext\nDA:1,1\nDA:2,0\nBRDA:1,1,1,1\nBRDA:1,1,2,0\nFN:1,(anonymous_1)\nFN:2,namedFn\nFNDA:1,(anonymous_1)\nend_of_record\n";
    let xml = r#"<?xml version="1.0" ?>
<!DOCTYPE coverage SYSTEM "https://cobertura.sourceforge.net/xml/coverage-04.dtd">
<coverage branch-rate="0.5" branches-covered="1" branches-valid="2" complexity="0" line-rate="0.5" lines-covered="1" lines-valid="2" timestamp="1346815648000" version="2.0.3">
    <sources>
        <source>.</source>
    </sources>
    <packages>
        <package line-rate="0.5" branch-rate="0.5" name="foo" complexity="0">
            <classes>
                <class branch-rate="0.5" complexity="0" filename="foo/file.ext" line-rate="0.5" name="foo.file.ext">
                    <methods>
                        <method name="(anonymous_1)" signature="" complexity="0" line-rate="1" branch-rate="1">
                            <lines>
                                <line hits="1" number="1" branch="false"/>
                            </lines>
                        </method>
                        <method name="namedFn" signature="" complexity="0" line-rate="0" branch-rate="0">
                            <lines>
                                <line hits="0" number="2" branch="false"/>
                            </lines>
                        </method>
                    </methods>
                    <lines>
                        <line branch="true" hits="1" number="1" condition-coverage="50% (1/2)"/>
                        <line branch="false" hits="0" number="2"/>
                    </lines>
                </class>
            </classes>
        </package>
    </packages>
</coverage>"#;
    let demangler = demangle::NullDemangler::new();
    let result = parse_lines(lcov.as_bytes().lines(), ".", &[]).unwrap();
    let lcov_xml = coverage_to_string(&result, 1_346_815_648_000, demangler).unwrap();
    assert_eq!(lcov_xml, xml);
}

#[test]
fn test_multi_package_deterministic_ordering() {
    // Packages and classes are inserted in scrambled (non-alphabetical) order
    // on purpose: the XML output must be sorted by key, never by hash order
    // or insertion order.
    let lcov = "SF:zoo/last.rs\nDA:1,1\nFN:1,zFunc\nFNDA:1,zFunc\nend_of_record\nSF:alpha/first.rs\nDA:1,1\nend_of_record\nSF:alpha/second.rs\nDA:1,0\nend_of_record\nSF:mid/single.rs\nDA:1,5\nend_of_record\n";
    let xml = include_str!("../tests/data/multi_package_deterministic_ordering.xml");
    let to_xml = |input: &str| {
        let result = parse_lines(input.as_bytes().lines(), ".", &[]).unwrap();
        coverage_to_string(&result, 1_346_815_648_000, demangle::NullDemangler::new()).unwrap()
    };

    // Golden snapshot: packages alphabetical, classes alphabetical within each
    // package. Regressing a BTreeMap to a HashMap would break this.
    assert_eq!(to_xml(lcov), xml);

    // Repeat runs must be byte-identical: HashMap iteration order is random
    // per instance, so hash-order instability would show up here even if a
    // single comparison could pass by luck.
    let first = to_xml(lcov);
    for _ in 0..10 {
        assert_eq!(to_xml(lcov), first);
    }

    // Output must not depend on the order records appear in the input.
    let reversed = "SF:mid/single.rs\nDA:1,5\nend_of_record\nSF:alpha/second.rs\nDA:1,0\nend_of_record\nSF:alpha/first.rs\nDA:1,1\nend_of_record\nSF:zoo/last.rs\nDA:1,1\nFN:1,zFunc\nFNDA:1,zFunc\nend_of_record\n";
    assert_eq!(to_xml(reversed), xml);
}

#[test]
fn test_demangle() {
    let lcov = "TN:\nSF:foo/foo.cpp\nFN:3,_ZN3Foo6answerEv\nFNDA:1,_ZN3Foo6answerEv\nFN:8,_ZN3Foo3sqrEi\nFNDA:1,_ZN3Foo3sqrEi\nDA:3,1\nDA:5,1\nDA:8,1\nDA:10,1\nend_of_record";
    #[cfg(target_os = "macos")]
    let demangler = demangle::CppDemangler::new("/opt/homebrew/opt/binutils/bin/c++filt").unwrap();
    #[cfg(not(target_os = "macos"))]
    let demangler = demangle::CppDemangler::new("c++filt").unwrap();
    let result = parse_lines(lcov.as_bytes().lines(), ".", &[]).unwrap();
    let lcov_xml = coverage_to_string(&result, 1_346_815_648_000, demangler).unwrap();
    let xml = r#"<?xml version="1.0" ?>
<!DOCTYPE coverage SYSTEM "https://cobertura.sourceforge.net/xml/coverage-04.dtd">
<coverage branch-rate="0" branches-covered="0" branches-valid="0" complexity="0" line-rate="1" lines-covered="4" lines-valid="4" timestamp="1346815648000" version="2.0.3">
    <sources>
        <source>.</source>
    </sources>
    <packages>
        <package line-rate="1" branch-rate="0" name="foo" complexity="0">
            <classes>
                <class branch-rate="0" complexity="0" filename="foo/foo.cpp" line-rate="1" name="foo.foo.cpp">
                    <methods>
                        <method name="Foo::sqr(int)" signature="" complexity="0" line-rate="1" branch-rate="1">
                            <lines>
                                <line hits="1" number="8" branch="false"/>
                            </lines>
                        </method>
                        <method name="Foo::answer()" signature="" complexity="0" line-rate="1" branch-rate="1">
                            <lines>
                                <line hits="1" number="3" branch="false"/>
                            </lines>
                        </method>
                    </methods>
                    <lines>
                        <line branch="false" hits="1" number="3"/>
                        <line branch="false" hits="1" number="5"/>
                        <line branch="false" hits="1" number="8"/>
                        <line branch="false" hits="1" number="10"/>
                    </lines>
                </class>
            </classes>
        </package>
    </packages>
</coverage>"#;
    assert_eq!(lcov_xml, xml);
}

#[test]
fn test_rust_method_signatures_preserve_hit_counts() {
    use std::fmt::Write as _;

    let cold = "_RNvCsa000000_4demo1f";
    let hot = "_RNvCsb000000_4demo1f";
    let shared_a = "_RNvCsa000000_4demo1gC3alt";
    let shared_b = "_RNvCsa000000_4demo1gC3dep";
    let distinct = "_RNvCsb000000_4demo1g";
    let with_id = "_RNvCsa000000_4demo1h";
    let blocked = "_RNvCsa000000_4demo1k";
    let unblocked = "_RNvCsb000000_4demo1k";
    let reserved_id = "demo::k [843f942282]";
    let cases = [
        (hot, ["demo::f", " [917922f2c2]", "7"]),
        (cold, ["demo::f", " [843f942282]", "0"]),
        (shared_a, ["demo::g", &format!(" [{shared_a}]"), "2"]),
        (shared_b, ["demo::g", &format!(" [{shared_b}]"), "0"]),
        (distinct, ["demo::g", &format!(" [{distinct}]"), "1"]),
        (with_id, ["demo::h", &format!(" [{with_id}]"), "1"]),
        ("demo::h", ["demo::h", " [demo::h]", "1"]),
        (blocked, ["demo::k", &format!(" [{blocked}]"), "1"]),
        (unblocked, ["demo::k", &format!(" [{unblocked}]"), "2"]),
        (reserved_id, [reserved_id, "", "1"]),
    ];
    let mut lcov = String::from("SF:demo/lib.rs\n");
    for (symbol, [_, _, hits]) in &cases {
        writeln!(lcov, "FN:1,{symbol}\nFNDA:{hits},{symbol}").unwrap();
    }
    lcov.push_str("DA:1,16\nend_of_record\n");
    let coverage = parse_lines(lcov.as_bytes().lines(), ".", &[]).unwrap();
    let xml = coverage_to_string(&coverage, 0, demangle::RustDemangler::new()).unwrap();

    let method = regex::Regex::new(
        r#"<method name="([^"]*)" signature="([^"]*)"[^>]*>\s*<lines>\s*<line hits="(\d+)""#,
    )
    .unwrap();
    let mut methods: Vec<_> = method
        .captures_iter(&xml)
        .map(|capture| capture.extract::<3>().1)
        .collect();
    let mut expected = cases.map(|(_, method)| method);
    methods.sort_unstable();
    expected.sort_unstable();

    assert_eq!(methods, expected);
    assert!(xml.contains("lines-covered=\"1\" lines-valid=\"1\""));
}

#[test]
fn test_mixed_collision_rules_and_stable_names() {
    // One class exercising all three signature rules at once:
    // - demo::f twice with different crate IDs -> CrateId suffixes
    // - demo::g twice with the same crate ID -> Symbol fallback for the group
    // - namedFn once, not a mangled symbol -> NoSuffix
    let lcov = "SF:demo/lib.rs\nFN:1,_RNvCsa000000_4demo1f\nFNDA:7,_RNvCsa000000_4demo1f\nFN:2,_RNvCsa000000_4demo1gC3alt\nFNDA:2,_RNvCsa000000_4demo1gC3alt\nFN:3,_RNvCsa000000_4demo1gC3dep\nFNDA:0,_RNvCsa000000_4demo1gC3dep\nFN:4,_RNvCsb000000_4demo1f\nFNDA:3,_RNvCsb000000_4demo1f\nFN:5,namedFn\nFNDA:1,namedFn\nDA:1,16\nDA:2,16\nDA:3,16\nDA:4,16\nDA:5,16\nend_of_record\n";
    let coverage = parse_lines(lcov.as_bytes().lines(), ".", &[]).unwrap();
    let xml = coverage_to_string(&coverage, 0, demangle::RustDemangler::new()).unwrap();

    // Disambiguation must never leak into the name attribute: methods keep
    // their demangled names even when signatures differ.
    let names: Vec<String> = regex::Regex::new(r#"<method name="([^"]*)""#)
        .unwrap()
        .captures_iter(&xml)
        .map(|capture| capture[1].to_owned())
        .collect();
    assert_eq!(
        names,
        ["demo::f", "demo::g", "demo::g", "demo::f", "namedFn"]
    );

    let expected = r#"<?xml version="1.0" ?>
<!DOCTYPE coverage SYSTEM "https://cobertura.sourceforge.net/xml/coverage-04.dtd">
<coverage branch-rate="0" branches-covered="0" branches-valid="0" complexity="0" line-rate="1" lines-covered="5" lines-valid="5" timestamp="0" version="2.0.3">
    <sources>
        <source>.</source>
    </sources>
    <packages>
        <package line-rate="1" branch-rate="0" name="demo" complexity="0">
            <classes>
                <class branch-rate="0" complexity="0" filename="demo/lib.rs" line-rate="1" name="demo.lib.rs">
                    <methods>
                        <method name="demo::f" signature=" [843f942282]" complexity="0" line-rate="1" branch-rate="1">
                            <lines>
                                <line hits="7" number="1" branch="false"/>
                            </lines>
                        </method>
                        <method name="demo::g" signature=" [_RNvCsa000000_4demo1gC3alt]" complexity="0" line-rate="1" branch-rate="1">
                            <lines>
                                <line hits="2" number="2" branch="false"/>
                            </lines>
                        </method>
                        <method name="demo::g" signature=" [_RNvCsa000000_4demo1gC3dep]" complexity="0" line-rate="0" branch-rate="0">
                            <lines>
                                <line hits="0" number="3" branch="false"/>
                            </lines>
                        </method>
                        <method name="demo::f" signature=" [917922f2c2]" complexity="0" line-rate="1" branch-rate="1">
                            <lines>
                                <line hits="3" number="4" branch="false"/>
                            </lines>
                        </method>
                        <method name="namedFn" signature="" complexity="0" line-rate="1" branch-rate="1">
                            <lines>
                                <line hits="1" number="5" branch="false"/>
                            </lines>
                        </method>
                    </methods>
                    <lines>
                        <line branch="false" hits="16" number="1"/>
                        <line branch="false" hits="16" number="2"/>
                        <line branch="false" hits="16" number="3"/>
                        <line branch="false" hits="16" number="4"/>
                        <line branch="false" hits="16" number="5"/>
                    </lines>
                </class>
            </classes>
        </package>
    </packages>
</coverage>"#;
    assert_eq!(xml, expected);
}

#[test]
fn test_demangle_rust() {
    let lcov = "TN:\nSF:foo/foo.cpp\nFN:3,_RNvC6_123foo3bar\nFNDA:1,_RINbNbCskIICzLVDPPb_5alloc5alloc8box_freeDINbNiB4_5boxed5FnBoxuEp6OutputuEL_ECs1iopQbuBiw2_3std\nFN:8,_RC3foo.llvm.9D1C9369\nFNDA:1,_RC3foo.llvm.9D1C9369\nDA:3,1\nDA:5,1\nDA:8,1\nDA:10,1\nend_of_record";
    let demangler = demangle::RustDemangler::new();
    let result = parse_lines(lcov.as_bytes().lines(), ".", &[]).unwrap();
    let lcov_xml = coverage_to_string(&result, 1_346_815_648_000, demangler).unwrap();
    let xml = r#"<?xml version="1.0" ?>
<!DOCTYPE coverage SYSTEM "https://cobertura.sourceforge.net/xml/coverage-04.dtd">
<coverage branch-rate="0" branches-covered="0" branches-valid="0" complexity="0" line-rate="1" lines-covered="4" lines-valid="4" timestamp="1346815648000" version="2.0.3">
    <sources>
        <source>.</source>
    </sources>
    <packages>
        <package line-rate="1" branch-rate="0" name="foo" complexity="0">
            <classes>
                <class branch-rate="0" complexity="0" filename="foo/foo.cpp" line-rate="1" name="foo.foo.cpp">
                    <methods>
                        <method name="foo" signature="" complexity="0" line-rate="1" branch-rate="1">
                            <lines>
                                <line hits="1" number="8" branch="false"/>
                            </lines>
                        </method>
                        <method name="alloc::alloc::box_free::&lt;dyn alloc::boxed::FnBox&lt;(), Output = ()&gt;&gt;" signature="" complexity="0" line-rate="1" branch-rate="1">
                            <lines>
                                <line hits="1" number="0" branch="false"/>
                            </lines>
                        </method>
                        <method name="123foo::bar" signature="" complexity="0" line-rate="0" branch-rate="0">
                            <lines>
                                <line hits="0" number="3" branch="false"/>
                            </lines>
                        </method>
                    </methods>
                    <lines>
                        <line branch="false" hits="1" number="3"/>
                        <line branch="false" hits="1" number="5"/>
                        <line branch="false" hits="1" number="8"/>
                        <line branch="false" hits="1" number="10"/>
                    </lines>
                </class>
            </classes>
        </package>
    </packages>
</coverage>"#;
    assert_eq!(lcov_xml, xml);
}
