//! `buse-probe`: a read-only check of what the printer shares on the local network.

use std::env;
use std::fs;
use std::io::{self, Write as _};
use std::net::Ipv4Addr;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use buse_printer::access_code::AccessCode;
use buse_printer::discovery::{self, Announcement};
use buse_printer::probe::{self, Check, Report};
use buse_printer::tls::{PrinterTls, bambu_lab_roots};
use buse_printer::{Ports, Target};
use zeroize::Zeroizing;

const RECORD_FOR: Duration = Duration::from_secs(120);

#[tokio::main]
async fn main() -> ExitCode {
    let result = run().await;
    if let Err(error) = &result {
        eprintln!("\nArrêt : {error}");
    }
    // Started with a double click, the window would close before anyone can read it.
    let _ = ask("\nAppuie sur Entrée pour fermer.");
    match result {
        Ok(true) => ExitCode::SUCCESS,
        _ => ExitCode::FAILURE,
    }
}

async fn run() -> io::Result<bool> {
    if env::args_os().len() > 1 {
        return Err(io::Error::other(
            "ce programme ne prend aucun argument. Le code d'accès se tape au clavier.",
        ));
    }
    println!("Sonde de Buse. Lecture seule : rien ne bouge, rien ne chauffe, rien ne s'imprime.\n");

    let target = find_printer().await?;
    let folder = output_folder()?;
    let tls = PrinterTls::new(&target.serial, bambu_lab_roots());

    println!("\nJe vérifie l'identité de l'imprimante.");
    let identity = probe::check_identity(&target, &tls).await;
    show(&identity);
    let trusted = identity.result.is_ok();
    let report = Report {
        checks: vec![identity],
        ..Report::default()
    };
    if !trusted {
        report.save(&folder)?;
        println!(
            "\nLe code d'accès n'a pas été demandé. Rapport : {}",
            folder.display()
        );
        return Ok(false);
    }

    println!("\nLe code d'accès est sur l'écran de l'imprimante, dans les réglages du réseau.");
    let code = ask_code()?;
    println!(
        "\nJe lis l'état, puis j'écoute pendant {} secondes.",
        RECORD_FOR.as_secs()
    );
    let report = probe::run(&target, &tls, &code, &folder, RECORD_FOR, report, show).await?;

    if report.is_conclusive() {
        println!("\nL'état et la caméra sont lisibles.");
        println!("Compare les températures avec l'écran, puis ouvre l'image.");
    } else {
        println!("\nL'étape 0 n'est pas concluante. Le rapport dit pourquoi.");
    }
    println!("Résultats : {}", folder.display());
    Ok(report.is_conclusive())
}

fn show(check: &Check) {
    match &check.result {
        Ok(detail) => println!("[réussi] {} : {detail}", check.name),
        Err(detail) => println!("[échoué] {} : {detail}", check.name),
    }
}

async fn find_printer() -> io::Result<Target> {
    println!(
        "Je cherche l'imprimante pendant {} secondes au plus.",
        discovery::LISTEN_FOR.as_secs()
    );
    println!("Si Windows demande une autorisation, accepte pour les réseaux privés.");
    let found = match discovery::listen(discovery::LISTEN_FOR).await {
        Ok(found) => found,
        Err(error) => {
            println!("Impossible d'écouter les annonces : {error}");
            Vec::new()
        }
    };
    for (index, printer) in found.iter().enumerate() {
        println!("  {}. {}", index + 1, label(printer));
    }
    if found.is_empty() {
        println!("Aucune imprimante entendue.");
    } else if let Some(printer) = choose(&found)? {
        return Ok(Target {
            host: printer.host,
            serial: printer.serial.clone(),
            ports: Ports::default(),
        });
    }

    println!("L'adresse IP et le numéro de série sont dans les réglages de l'imprimante.");
    let host = ask_until("Adresse IP : ", |text| {
        text.parse::<Ipv4Addr>().ok().filter(discovery::is_local)
    })?;
    let serial = ask_until("Numéro de série : ", |text| {
        discovery::is_serial(text).then(|| text.to_ascii_uppercase())
    })?;
    Ok(Target {
        host,
        serial,
        ports: Ports::default(),
    })
}

fn label(printer: &Announcement) -> String {
    let model = match printer.model.as_deref() {
        Some("N1") => "A1 mini",
        Some(code) => code,
        None => "modèle inconnu",
    };
    let name = printer.name.as_deref().unwrap_or("sans nom");
    format!(
        "{name}, {model}, {}, série {}",
        printer.host, printer.serial
    )
}

fn choose(found: &[Announcement]) -> io::Result<Option<&Announcement>> {
    let prompt = format!(
        "Numéro de ton imprimante (1 à {}, 0 pour saisir l'adresse) : ",
        found.len()
    );
    ask_until(&prompt, |text| {
        let index: usize = text.parse().ok()?;
        (index <= found.len()).then(|| index.checked_sub(1).map(|index| &found[index]))
    })
}

fn ask(prompt: &str) -> io::Result<String> {
    print!("{prompt}");
    io::stdout().flush()?;
    let mut line = String::new();
    if io::stdin().read_line(&mut line)? == 0 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "aucune saisie",
        ));
    }
    Ok(line.trim().to_owned())
}

fn ask_until<T>(prompt: &str, parse: impl Fn(&str) -> Option<T>) -> io::Result<T> {
    loop {
        if let Some(value) = parse(&ask(prompt)?) {
            return Ok(value);
        }
        println!("Cette valeur ne convient pas.");
    }
}

fn ask_code() -> io::Result<AccessCode> {
    loop {
        let text = Zeroizing::new(rpassword::prompt_password(
            "Code d'accès (il ne s'affiche pas) : ",
        )?);
        if let Some(code) = AccessCode::parse(&text) {
            return Ok(code);
        }
        println!("Ce code ne convient pas.");
    }
}

/// A new folder in the user's own data, away from the repository.
fn output_folder() -> io::Result<PathBuf> {
    let base = if cfg!(windows) {
        env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share"))
    };
    let base = base.ok_or_else(|| io::Error::other("dossier de l'utilisateur introuvable"))?;
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_secs();
    let folder = base.join("Buse").join(format!("sonde-{seconds}"));
    fs::create_dir_all(&folder)?;
    Ok(folder)
}
