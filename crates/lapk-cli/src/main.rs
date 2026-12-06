mod build_cmd;
mod scaffold;

use std::path::PathBuf;
use std::process::Command;

use clap::{Parser, Subcommand, ValueEnum};
use lapk_core::TargetAbi;

#[derive(Parser)]
#[command(
    name = "lapk",
    about = "Zero-JDK / Zero-Gradle pure-Rust Android APK scaffold (no_std + cdylib + WebView)"
)]
struct Cli {
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Clone, Copy, ValueEnum)]
enum AbiArg {
    X86_64,
    #[value(name = "arm64-v8a")]
    Arm64V8a,
}

impl From<AbiArg> for TargetAbi {
    fn from(v: AbiArg) -> Self {
        match v {
            AbiArg::X86_64 => TargetAbi::X86_64,
            AbiArg::Arm64V8a => TargetAbi::Arm64V8a,
        }
    }
}

#[derive(Subcommand)]
enum Cmd {
    /// 检查本机 NDK、Rust Android 目标与 Waydroid/adb 状态
    Doctor,
    /// 生成一个零 Java/Gradle 的 Rust Android + WebView 项目骨架
    New {
        name: String,
        #[arg(long, default_value = ".")]
        dir: PathBuf,
    },
    /// 纯 Rust 编译 cdylib + 打包 + 16KiB 对齐 + v2/v3 签名输出 APK
    Build {
        #[arg(long, default_value = "config/lapk.toml")]
        config: PathBuf,
        #[arg(long)]
        release: bool,
        #[arg(long)]
        abi: Option<AbiArg>,
    },
    /// 构建 APK 并直接安装启动到 Waydroid / Android 设备
    Run {
        #[arg(long, default_value = "config/lapk.toml")]
        config: PathBuf,
        #[arg(long)]
        release: bool,
        #[arg(long)]
        abi: Option<AbiArg>,
        #[arg(long)]
        serial: Option<String>,
    },
}

fn main() {
    let cli = Cli::parse();
    let res = match cli.command {
        Cmd::Doctor => run_doctor(),
        Cmd::New { name, dir } => scaffold::scaffold_project(&name, &dir).map(|p| {
            println!("已创建零 Java Rust Android 项目: {}", p.display());
            println!("  cd {} && lapk build --config lapk.toml", p.display());
        }),
        Cmd::Build {
            config,
            release,
            abi,
        } => build_cmd::build_apk(&config, release, abi.map(Into::into)).map(|out| {
            println!(
                "APK 构建并自检通过: {} ({} bytes, schemes: {})",
                out.apk_path.display(),
                out.bytes,
                out.schemes
            );
        }),
        Cmd::Run {
            config,
            release,
            abi,
            serial,
        } => build_cmd::load_config(&config).and_then(|cfg| {
            let out = build_cmd::build_apk(&config, release, abi.map(Into::into))?;
            println!(
                "APK 就绪: {} ({} bytes, schemes: {})",
                out.apk_path.display(),
                out.bytes,
                out.schemes
            );
            build_cmd::install_and_launch(&out.apk_path, &cfg.app.package, serial.as_deref())?;
            println!(
                "已安装并启动 {}/org.lilyco.shell.WebViewActivity",
                cfg.app.package
            );
            Ok(())
        }),
    };
    if let Err(err) = res {
        eprintln!("lapk error: {err}");
        std::process::exit(1);
    }
}

fn run_doctor() -> Result<(), build_cmd::CliError> {
    println!("=== lapk doctor (零 JDK / 零 Gradle 纯 Rust Android APK) ===");
    match build_cmd::find_ndk_root() {
        Ok(ndk) => println!("NDK:      OK ({})", ndk.display()),
        Err(e) => println!("NDK:      MISSING ({e})"),
    }
    if let Ok(out) = Command::new("adb").arg("devices").output() {
        println!("ADB:\n{}", String::from_utf8_lossy(&out.stdout).trim());
    }
    Ok(())
}
