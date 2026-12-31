//! Command contract: every command the JS side calls has a Rust handler on every platform that calls it.
//!
//! A command that is missing from `generate_handler!` surfaces in the webview as "Command X not found" (a missing ACL
//! permission would say "not allowed"). `permission_state` shipped like that: the Flex app called it, the build manifest
//! and the ACL named it, no handler existed, so the Windows Push test could never read the permission. This test parses
//! the real sources (no list to forget to update) and fails when the three views disagree.
//!
//! Runs on any host: it reads files, it does not build for the target platforms.

use std::{collections::BTreeSet, fs, path::PathBuf};

/// The commands the Flex app (`packages/shared/push/src/native.ts`) invokes, on every platform it pushes on.
/// The Flex repo pins the same list in `packages/shared/push/__tests__/native-contract.spec.ts`; change both together.
const APP_COMMANDS: &[&str] = &[
    "permission_state",
    "request_permission",
    "register_for_push_notifications",
    "create_channel",
    "set_click_listener_active",
    "notify",
    "set_badge_count",
    "get_active",
    "remove_active",
];

/// Desktop only: `addPluginListener` goes through these on desktop, mobile has its own listener bridge.
const APP_DESKTOP_COMMANDS: &[&str] = &["register_listener", "remove_listener"];

const APP_PLATFORMS: &[&str] = &["android", "ios", "macos", "windows"];

fn read(path: &str) -> String {
    let full = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(path);
    fs::read_to_string(&full).unwrap_or_else(|e| panic!("{}: {e}", full.display()))
}

/// Target description a `cfg(...)` is evaluated against.
struct Target {
    os: &'static str,
    features: &'static [&'static str],
}

impl Target {
    fn mobile(&self) -> bool {
        matches!(self.os, "android" | "ios")
    }
    fn desktop(&self) -> bool {
        !self.mobile()
    }
}

/// A tiny `cfg` evaluator: `desktop`, `mobile`, `target_os = ".."`, `feature = ".."`, `not`, `all`, `any`.
fn eval_cfg(expr: &str, t: &Target) -> bool {
    let expr = expr.trim();
    if let Some(inner) = call(expr, "not") {
        return !eval_cfg(inner, t);
    }
    if let Some(inner) = call(expr, "all") {
        return split_args(inner).iter().all(|a| eval_cfg(a, t));
    }
    if let Some(inner) = call(expr, "any") {
        return split_args(inner).iter().any(|a| eval_cfg(a, t));
    }
    match expr {
        "desktop" => return t.desktop(),
        "mobile" => return t.mobile(),
        _ => {}
    }
    if let Some((key, value)) = expr.split_once('=') {
        let value = value.trim().trim_matches('"');
        return match key.trim() {
            "target_os" => t.os == value,
            "feature" => t.features.contains(&value),
            other => panic!("unsupported cfg key {other}"),
        };
    }
    panic!("unsupported cfg expression `{expr}`");
}

fn call<'a>(expr: &'a str, name: &str) -> Option<&'a str> {
    let rest = expr.strip_prefix(name)?.trim_start();
    rest.strip_prefix('(')?.strip_suffix(')')
}

fn split_args(s: &str) -> Vec<&str> {
    let (mut depth, mut start, mut out) = (0usize, 0usize, Vec::new());
    for (i, c) in s.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                out.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    if !s[start..].trim().is_empty() {
        out.push(&s[start..]);
    }
    out
}

/// Handler entries of `generate_handler![ .. ]` in `src/lib.rs`: (cfg expression if any, command name).
fn handler_entries() -> Vec<(Option<String>, String)> {
    let lib = read("src/lib.rs");
    let start = lib
        .find("generate_handler![")
        .expect("generate_handler! in src/lib.rs")
        + "generate_handler![".len();
    let end = start + lib[start..].find("])").expect("end of generate_handler!");
    let mut entries = Vec::new();
    let mut pending: Option<String> = None;
    for line in lib[start..end]
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("//"))
    {
        if let Some(cfg) = line
            .strip_prefix("#[cfg(")
            .and_then(|l| l.strip_suffix(")]"))
        {
            pending = Some(cfg.to_owned());
        } else if let Some(path) = line.strip_suffix(',') {
            let name = path.rsplit("::").next().unwrap().to_owned();
            entries.push((pending.take(), name));
        } else {
            panic!("unparsed handler line `{line}`");
        }
    }
    entries
}

fn handlers_for(t: &Target) -> BTreeSet<String> {
    handler_entries()
        .into_iter()
        .filter(|(cfg, _)| cfg.as_ref().is_none_or(|c| eval_cfg(c, t)))
        .map(|(_, name)| name)
        .collect()
}

/// `COMMANDS` in build.rs: the commands the build manifest generates `allow-*` permissions for.
fn manifest_commands() -> BTreeSet<String> {
    let build = read("build.rs");
    let start = build.find("const COMMANDS").expect("COMMANDS in build.rs");
    let body = &build[start..start + build[start..].find("];").expect("end of COMMANDS")];
    body.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

/// Names the guest-js API invokes (`plugin:notifications|<name>`).
fn guest_js_commands() -> BTreeSet<String> {
    read("guest-js/index.ts")
        .split("plugin:notifications|")
        .skip(1)
        .map(|rest| {
            rest.chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect()
        })
        .collect()
}

fn permission_set() -> BTreeSet<String> {
    read("permissions/default.toml")
        .lines()
        .filter_map(|l| l.trim().strip_prefix("\"allow-"))
        .filter_map(|l| l.strip_suffix("\","))
        .map(|l| l.replace('-', "_"))
        .collect()
}

#[test]
fn every_app_command_has_a_handler_on_every_app_platform() {
    for os in APP_PLATFORMS {
        // The app builds the plugin without its default features; push is on or off per lane, so both must hold.
        for features in [&[][..], &["push-notifications"][..]] {
            let target = Target { os, features };
            let handlers = handlers_for(&target);
            let desktop = target.desktop();
            for command in APP_COMMANDS
                .iter()
                .chain(APP_DESKTOP_COMMANDS.iter().filter(|_| desktop))
            {
                assert!(
                    handlers.contains(*command),
                    "`{command}` has no handler on {os} (features {features:?}): the webview would say \"Command {command} not found\". Handlers there: {handlers:?}"
                );
            }
        }
    }
}

#[test]
fn every_guest_js_command_has_a_handler_somewhere_and_a_permission() {
    let any_platform: BTreeSet<String> = ["android", "ios", "macos", "windows", "linux"]
        .iter()
        .flat_map(|os| {
            handlers_for(&Target {
                os,
                features: &["push-notifications"],
            })
        })
        .collect();
    let manifest = manifest_commands();
    for command in guest_js_commands() {
        assert!(
            any_platform.contains(&command),
            "guest-js calls `{command}`, no handler on any platform"
        );
        assert!(
            manifest.contains(&command),
            "guest-js calls `{command}`, missing from COMMANDS in build.rs (no allow- permission)"
        );
    }
}

#[test]
fn app_commands_are_in_the_manifest_and_the_default_permission_set() {
    let manifest = manifest_commands();
    let defaults = permission_set();
    for command in APP_COMMANDS {
        assert!(
            manifest.contains(*command),
            "`{command}` is missing from COMMANDS in build.rs"
        );
        assert!(
            defaults.contains(*command),
            "`{command}` has no allow- entry in permissions/default.toml"
        );
    }
}

#[test]
fn the_evaluator_reads_the_platform_gates() {
    let win = Target {
        os: "windows",
        features: &[],
    };
    let linux_push = Target {
        os: "linux",
        features: &["push-notifications"],
    };
    assert!(handlers_for(&win).contains("get_push_channel"));
    assert!(!handlers_for(&win).contains("list_distributors"));
    assert!(handlers_for(&linux_push).contains("list_distributors"));
    assert!(!handlers_for(&linux_push).contains("get_push_channel"));
}
