use contract::{FakeBitbucket, Outcome, Reply, cli_binary};
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tempfile::TempDir;

const SCRIPT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../install.sh");
const PATH_LINE: &str = "export PATH=\"$HOME/.bitbucket-cli/bin:$PATH\" # bitbucket-cli";
const TARGETS: [(&str, &str, &str); 4] = [
    ("Darwin", "arm64", "aarch64-apple-darwin"),
    ("Darwin", "x86_64", "x86_64-apple-darwin"),
    ("Linux", "aarch64", "aarch64-unknown-linux-musl"),
    ("Linux", "x86_64", "x86_64-unknown-linux-musl"),
];

struct Machine {
    home: TempDir,
    stubs: TempDir,
    releases: FakeBitbucket,
    env: Vec<(String, String)>,
}

impl Machine {
    fn new() -> Self {
        let machine = Self {
            home: TempDir::new().unwrap(),
            stubs: TempDir::new().unwrap(),
            releases: FakeBitbucket::start(),
            env: vec![("SHELL".into(), "/bin/zsh".into())],
        };
        machine.stub("sysctl", "exit 1");
        machine.running_on("Linux", "x86_64")
    }

    fn running_on(self, os: &str, arch: &str) -> Self {
        self.stub(
            "uname",
            &format!("[ \"$1\" = -s ] && echo {os} || echo {arch}"),
        );
        self
    }

    fn with_env(mut self, name: &str, value: &str) -> Self {
        self.env.push((name.into(), value.into()));
        self
    }

    fn stub(&self, name: &str, script: &str) {
        write_executable(
            &self.stubs.path().join(name),
            format!("#!/bin/sh\n{script}\n").as_bytes(),
        );
    }

    fn publish(&self, version: &str, target: &str, binary: &[u8]) {
        let sums = format!("{}  bitbucket-{target}\n", sha256(binary));
        self.publish_with_sums(version, target, binary, &sums);
    }

    fn publish_with_sums(&self, version: &str, target: &str, binary: &[u8], sums: &str) {
        self.releases
            .on(
                "GET /latest",
                Reply::Redirect(format!("/2.0/tag/{version}")),
            )
            .on(&format!("GET /tag/{version}"), Reply::Text("page".into()))
            .on(
                &format!("GET /download/{version}/bitbucket-{target}"),
                Reply::Bytes(binary.into()),
            )
            .on(
                &format!("GET /download/{version}/SHA256SUMS"),
                Reply::Text(sums.into()),
            );
    }

    /// Leaves out folders with a `bitbucket`, so results do not depend on this computer.
    fn path(&self) -> String {
        let inherited = std::env::var_os("PATH").unwrap();
        let clean = std::env::split_paths(&inherited)
            .filter(|folder| std::fs::symlink_metadata(folder.join("bitbucket")).is_err());
        let folders = std::iter::once(self.stubs.path().to_owned()).chain(clean);
        std::env::join_paths(folders)
            .unwrap()
            .into_string()
            .unwrap()
    }

    fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command
            .env_clear()
            .env("PATH", self.path())
            .env("HOME", self.home.path())
            .env("BITBUCKET_RELEASES_URL", self.releases.url())
            .envs(self.env.iter().map(|(name, value)| (name, value)));
        command
    }

    /// Feeds the script through stdin, as `curl ... | bash` does.
    fn install(&self) -> Outcome {
        let script = std::fs::File::open(SCRIPT).unwrap();
        let output = self
            .command("bash")
            .stdin(Stdio::from(script))
            .output()
            .unwrap();
        Outcome {
            code: output.status.code(),
            stdout: String::from_utf8(output.stdout).unwrap(),
            stderr: String::from_utf8(output.stderr).unwrap(),
        }
    }

    fn installed(&self) -> PathBuf {
        self.home.path().join(".bitbucket-cli/bin/bitbucket")
    }

    fn read(&self, file: &str) -> String {
        std::fs::read_to_string(self.home.path().join(file)).unwrap_or_default()
    }

    #[track_caller]
    fn assert_refuses(&self, reason: &str) {
        let outcome = self.install();
        assert_ne!(outcome.code, Some(0));
        assert!(outcome.stderr.contains(reason), "{}", outcome.stderr);
    }

    #[track_caller]
    fn assert_no_leftovers(&self) {
        let folder = self.home.path().join(".bitbucket-cli/bin");
        let names: Vec<_> = std::fs::read_dir(folder)
            .map(|entries| entries.map(|entry| entry.unwrap().file_name()).collect())
            .unwrap_or_default();
        assert!(names.iter().all(|name| name == "bitbucket"), "{names:?}");
    }
}

fn write_executable(path: &Path, bytes: &[u8]) {
    std::fs::write(path, bytes).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn sha256(bytes: &[u8]) -> String {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), bytes).unwrap();
    let output = Command::new("shasum")
        .args(["-a", "256"])
        .arg(file.path())
        .output()
        .unwrap();
    String::from_utf8(output.stdout).unwrap()[..64].to_owned()
}

fn fake_cli(version: &str) -> Vec<u8> {
    format!("#!/bin/sh\necho {version}\n").into_bytes()
}

#[test]
fn each_supported_machine_gets_its_binary() {
    for (os, arch, target) in TARGETS {
        let machine = Machine::new().running_on(os, arch);
        machine.publish("2.0.0", target, &fake_cli("2.0.0"));
        let outcome = machine.install();
        assert_eq!(outcome.code, Some(0), "{}", outcome.stderr);
        assert_eq!(
            std::fs::read(machine.installed()).unwrap(),
            fake_cli("2.0.0")
        );
        assert!(
            outcome
                .stdout
                .contains(&format!("Installing bitbucket 2.0.0 for {target}"))
        );
        machine.assert_no_leftovers();
    }
}

#[test]
fn rosetta_terminals_get_the_arm_binary() {
    let machine = Machine::new().running_on("Darwin", "x86_64");
    machine.stub("sysctl", "echo 1");
    machine.publish("2.0.0", "aarch64-apple-darwin", &fake_cli("2.0.0"));
    assert_eq!(machine.install().code, Some(0));
}

#[test]
fn installing_again_updates_and_keeps_one_path_line() {
    let machine = Machine::new();
    std::fs::write(machine.home.path().join(".zshrc"), "alias ll='ls -l'").unwrap();
    machine.publish("2.0.0", TARGETS[3].2, &fake_cli("2.0.0"));
    machine.publish("2.0.1", TARGETS[3].2, &fake_cli("2.0.1"));
    assert_eq!(machine.install().code, Some(0));
    assert_eq!(
        std::fs::read(machine.installed()).unwrap(),
        fake_cli("2.0.0")
    );
    assert_eq!(machine.install().code, Some(0));
    assert_eq!(
        std::fs::read(machine.installed()).unwrap(),
        fake_cli("2.0.1")
    );
    assert_eq!(
        machine.read(".zshrc"),
        format!("alias ll='ls -l'\n{PATH_LINE}\n")
    );
}

#[test]
fn the_path_line_goes_to_the_startup_file_of_the_shell() {
    for (shell, os, file) in [
        ("/bin/zsh", "Linux", ".zshrc"),
        ("/bin/bash", "Linux", ".bashrc"),
        ("/bin/bash", "Darwin", ".bash_profile"),
    ] {
        let machine = Machine::new()
            .running_on(os, "x86_64")
            .with_env("SHELL", shell);
        let target = if os == "Linux" {
            TARGETS[3].2
        } else {
            TARGETS[1].2
        };
        machine.publish("2.0.0", target, &fake_cli("2.0.0"));
        assert_eq!(machine.install().code, Some(0));
        assert_eq!(
            machine.read(file).matches(PATH_LINE).count(),
            1,
            "{shell} on {os}"
        );
    }
}

#[test]
fn profile_dev_null_changes_no_startup_file() {
    let machine = Machine::new().with_env("PROFILE", "/dev/null");
    machine.publish("2.0.0", TARGETS[3].2, &fake_cli("2.0.0"));
    let outcome = machine.install();
    assert_eq!(outcome.code, Some(0));
    assert!(outcome.stdout.contains(PATH_LINE));
    let entries: Vec<_> = std::fs::read_dir(machine.home.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(entries, [".bitbucket-cli"]);
}

#[test]
fn failures_explain_themselves_and_keep_the_old_version() {
    let target = TARGETS[3].2;
    let good = fake_cli("2.0.1");
    let old = fake_cli("2.0.0");
    let with_old_version = || {
        let machine = Machine::new();
        std::fs::create_dir_all(machine.installed().parent().unwrap()).unwrap();
        write_executable(&machine.installed(), &old);
        machine
    };

    let offline = with_old_version().with_env("BITBUCKET_RELEASES_URL", "http://127.0.0.1:1");
    offline.assert_refuses("could not reach http://127.0.0.1:1");

    let tampered = with_old_version();
    tampered.publish_with_sums(
        "2.0.1",
        target,
        &good,
        &format!("{}  bitbucket-{target}\n", "0".repeat(64)),
    );
    tampered.assert_refuses("checksum of bitbucket-x86_64-unknown-linux-musl does not match");

    let unlisted = with_old_version();
    unlisted.publish_with_sums("2.0.1", target, &good, "abc  something-else\n");
    unlisted.assert_refuses("SHA256SUMS has no entry");

    let unknown = with_old_version().running_on("Linux", "riscv64");
    unknown.assert_refuses("there is no bitbucket binary for Linux riscv64");

    let uploading = with_old_version();
    uploading.publish("2.0.1", "other-target", &good);
    uploading.assert_refuses("could not download 2.0.1/bitbucket-x86_64-unknown-linux-musl");

    let broken = with_old_version();
    broken.publish("2.0.1", target, b"#!/bin/sh\nexit 1\n");
    broken.assert_refuses("does not run on this machine");

    for machine in [offline, tampered, unlisted, unknown, uploading, broken] {
        assert_eq!(std::fs::read(machine.installed()).unwrap(), old);
        assert_eq!(machine.read(".zshrc"), "");
        machine.assert_no_leftovers();
    }
}

#[test]
fn a_cut_off_download_of_the_script_runs_nothing() {
    let script = std::fs::read_to_string(SCRIPT).unwrap();
    for length in [
        script.len() / 3,
        script.len() / 2,
        script.len() - "main \"$@\"\n".len(),
    ] {
        let machine = Machine::new();
        machine.publish("2.0.0", TARGETS[3].2, &fake_cli("2.0.0"));
        let part = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(part.path(), &script[..length]).unwrap();
        machine.command("bash").arg(part.path()).output().unwrap();
        assert!(!machine.home.path().join(".bitbucket-cli").exists());
        assert!(machine.releases.requests().is_empty());
    }
}

#[test]
fn an_npm_copy_is_reported_but_not_touched() {
    let machine = Machine::new();
    let prefix = machine.home.path().join("npm");
    let package = prefix.join("lib/node_modules/@hungnb94/bitbucket-cli/dist/index.js");
    std::fs::create_dir_all(package.parent().unwrap()).unwrap();
    std::fs::create_dir_all(prefix.join("bin")).unwrap();
    write_executable(&package, b"npm copy");
    let link = prefix.join("bin/bitbucket");
    symlink(
        "../lib/node_modules/@hungnb94/bitbucket-cli/dist/index.js",
        &link,
    )
    .unwrap();
    let path = format!("{}:{}", prefix.join("bin").display(), machine.path());
    let machine = machine.with_env("PATH", &path);
    machine.publish("2.0.0", TARGETS[3].2, &fake_cli("2.0.0"));

    let outcome = machine.install();
    assert_eq!(outcome.code, Some(0));
    let advice = format!(
        "npm uninstall -g --prefix \"{}\" @hungnb94/bitbucket-cli",
        prefix.display()
    );
    assert!(outcome.stdout.contains(&advice), "{}", outcome.stdout);
    assert_eq!(std::fs::read(&package).unwrap(), b"npm copy");
    assert!(link.is_symlink());
}

/// Uses the real binary, the real machine name, and a new login shell.
#[test]
fn a_new_terminal_runs_the_installed_version_before_an_npm_copy() {
    let target = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64") => TARGETS[0].2,
        ("macos", _) => TARGETS[1].2,
        (_, "aarch64") => TARGETS[2].2,
        _ => TARGETS[3].2,
    };
    let binary = std::fs::read(cli_binary()).unwrap();
    for shell in ["/bin/bash", "/bin/zsh"] {
        if !Path::new(shell).exists() {
            continue;
        }
        let machine = Machine::new().with_env("SHELL", shell);
        std::fs::remove_file(machine.stubs.path().join("uname")).unwrap();
        machine.stub("bitbucket", "echo npm copy");
        machine.publish("2.0.0", target, &binary);
        let outcome = machine.install();
        assert_eq!(outcome.code, Some(0), "{}", outcome.stderr);
        let is_login = shell.ends_with("bash") && cfg!(target_os = "macos");
        let output = machine
            .command(shell)
            .args([
                if is_login { "-lic" } else { "-ic" },
                "command -v bitbucket; bitbucket --version",
            ])
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let lines = String::from_utf8(output.stdout).unwrap();
        let expected = Command::new(cli_binary())
            .arg("--version")
            .output()
            .unwrap();
        assert_eq!(
            lines,
            format!(
                "{}\n{}",
                machine.installed().display(),
                String::from_utf8(expected.stdout).unwrap()
            ),
            "{shell}"
        );
    }
}
