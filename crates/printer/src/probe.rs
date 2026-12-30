//! Step 0: finds out what a real printer lets us read, and writes it down.

use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{self, BufWriter, Write as _};
use std::path::Path;
use std::time::Duration;

use serde_json::Value;
use tokio::sync::mpsc;
use tokio::time::{Instant, timeout_at};

use crate::Target;
use crate::access_code::AccessCode;
use crate::redact::Redactor;
use crate::status::{self, DeveloperMode, Snapshot, StatusError};
use crate::tls::PrinterTls;
use crate::{camera, files};

const FIRST_STATE_TIMEOUT: Duration = Duration::from_secs(20);

pub const MESSAGES_FILE: &str = "messages.jsonl";
pub const PICTURE_FILE: &str = "camera.jpg";
pub const REPORT_FILE: &str = "rapport.md";

/// One thing the probe tried, with what happened.
#[derive(Clone, Debug)]
pub struct Check {
    pub name: &'static str,
    pub result: Result<String, String>,
}

#[derive(Debug, Default)]
pub struct Report {
    pub checks: Vec<Check>,
    pub snapshot: Option<Snapshot>,
    pub firmware: Option<String>,
}

impl Report {
    fn add(
        &mut self,
        name: &'static str,
        result: Result<String, String>,
        show: &mut impl FnMut(&Check),
    ) {
        let check = Check { name, result };
        show(&check);
        self.checks.push(check);
    }

    /// The state and the picture are what step 0 stands on.
    pub fn is_conclusive(&self) -> bool {
        ["Certificat", "État", "Caméra"].iter().all(|name| {
            self.checks
                .iter()
                .any(|check| check.name == *name && check.result.is_ok())
        })
    }

    pub fn to_markdown(&self) -> String {
        let mut text = String::from("# Rapport de l'étape 0\n\n");
        let _ = writeln!(
            text,
            "Micrologiciel : {}\n",
            self.firmware.as_deref().unwrap_or("inconnu")
        );
        for Check { name, result } in &self.checks {
            let _ = match result {
                Ok(detail) => writeln!(text, "- **{name}** : réussi, {detail}"),
                Err(detail) => writeln!(text, "- **{name}** : échoué, {detail}"),
            };
        }
        text
    }

    pub fn save(&self, folder: &Path) -> io::Result<()> {
        fs::write(folder.join(REPORT_FILE), self.to_markdown())
    }
}

/// Checks the certificate. The access code is not needed, and should not be asked for if it fails.
pub async fn check_identity(target: &Target, tls: &PrinterTls) -> Check {
    let result = match tls.verify_identity(target).await {
        Ok(()) => Ok("signé par Bambu Lab, au bon numéro de série.".into()),
        Err(error) if PrinterTls::is_wrong_printer(&error) => {
            Err("le certificat appartient à un autre numéro de série.".into())
        }
        Err(error) => {
            let error = error.to_string().replace(&target.serial, "<masqué>");
            Err(match tls.certificate() {
                Some(seen) => format!(
                    "{error} (émetteur : {}, version {}, valable jusqu'au {})",
                    seen.issuer, seen.version, seen.valid_until
                ),
                None => error,
            })
        }
    };
    Check {
        name: "Certificat",
        result,
    }
}

/// Reads the state, takes a picture and lists the storage while recording messages.
pub async fn run(
    target: &Target,
    tls: &PrinterTls,
    code: &AccessCode,
    folder: &Path,
    listen_for: Duration,
    mut report: Report,
    mut show: impl FnMut(&Check),
) -> io::Result<Report> {
    let redactor = Redactor::new(target, code);
    let (sender, mut receiver) = mpsc::unbounded_channel();
    let recording = tokio::spawn({
        let (target, tls, code) = (target.clone(), tls.clone(), code.clone());
        async move { status::record(&target, &tls, &code, listen_for, sender).await }
    });

    let mut messages = Vec::new();
    let mut connected = true;
    let deadline = Instant::now() + FIRST_STATE_TIMEOUT.min(listen_for);
    while report.snapshot.is_none() {
        match timeout_at(deadline, receiver.recv()).await {
            Ok(Some(message)) => {
                report.snapshot = Snapshot::from_message(&message);
                messages.push(message);
            }
            Ok(None) => {
                connected = false;
                break;
            }
            Err(_) => break,
        }
    }

    if !connected {
        // The recording has ended, so this does not wait.
        let error = match recording.await.map_err(io::Error::other)? {
            Ok(()) => "aucun état complet reçu.".to_owned(),
            Err(error) => {
                let refused = matches!(error, StatusError::CodeRefused);
                let detail = redactor.text(&error.to_string());
                if refused {
                    // Trying the other services would only add failed logins.
                    report.add("État", Err(detail), &mut show);
                    report.save(folder)?;
                    return Ok(report);
                }
                detail
            }
        };
        report.add("État", Err(error), &mut show);
        try_other_services(target, tls, code, folder, &redactor, &mut report, &mut show).await?;
        save_messages(folder, &redactor, &messages)?;
        report.save(folder)?;
        return Ok(report);
    }

    let state = match &report.snapshot {
        Some(snapshot) => Ok(format!(
            "reçu en entier.\n{}",
            describe(snapshot).trim_end()
        )),
        None => Err("connecté, mais aucun état complet reçu.".into()),
    };
    report.add("État", state, &mut show);
    try_other_services(target, tls, code, folder, &redactor, &mut report, &mut show).await?;

    while let Some(message) = receiver.recv().await {
        messages.push(message);
    }
    report.firmware = messages
        .iter()
        .find_map(status::firmware)
        .map(str::to_owned);
    save_messages(folder, &redactor, &messages)?;
    let recorded = match recording.await.map_err(io::Error::other)? {
        Ok(()) => Ok(format!("{} messages enregistrés.", messages.len())),
        Err(error) => Err(format!(
            "{} ({} messages reçus avant)",
            redactor.text(&error.to_string()),
            messages.len()
        )),
    };
    report.add("Écoute", recorded, &mut show);
    report.save(folder)?;
    Ok(report)
}

async fn try_other_services(
    target: &Target,
    tls: &PrinterTls,
    code: &AccessCode,
    folder: &Path,
    redactor: &Redactor,
    report: &mut Report,
    show: &mut impl FnMut(&Check),
) -> io::Result<()> {
    let picture = match camera::take_picture(target, tls, code).await {
        Ok(picture) => {
            fs::write(folder.join(PICTURE_FILE), &picture)?;
            Ok(format!("une image de {} Ko.", picture.len().div_ceil(1024)))
        }
        Err(error) => Err(redactor.text(&error.to_string())),
    };
    report.add("Caméra", picture, show);
    let listing = files::count_root_entries(target, tls, code)
        .await
        .map(|count| format!("{count} éléments à la racine, rien n'a été écrit."))
        .map_err(|error| redactor.text(&error.to_string()));
    report.add("Fichiers", listing, show);
    Ok(())
}

fn save_messages(folder: &Path, redactor: &Redactor, messages: &[Value]) -> io::Result<()> {
    let mut file = BufWriter::new(File::create(folder.join(MESSAGES_FILE))?);
    for message in messages {
        writeln!(file, "{}", redactor.message(message))?;
    }
    file.flush()
}

fn describe(snapshot: &Snapshot) -> String {
    let degrees = |value: Option<f64>| match value {
        Some(value) => format!("{value:.1} °C").replace('.', ","),
        None => "inconnue".into(),
    };
    let or_unknown = |value: &Option<String>| value.clone().unwrap_or_else(|| "inconnu".into());
    let developer_mode = match snapshot.developer_mode {
        DeveloperMode::LooksOn => "semble actif",
        DeveloperMode::LooksOff => "semble inactif",
        DeveloperMode::Unknown => "inconnu",
    };
    format!(
        "  - État : {}\n  - Buse : {} (cible {})\n  - Plateau : {} (cible {})\n  \
         - Diamètre de buse : {}\n  - Fil déclaré : {}\n  - Mode développeur : {developer_mode}\n",
        snapshot.state,
        degrees(snapshot.nozzle),
        degrees(snapshot.nozzle_target),
        degrees(snapshot.bed),
        degrees(snapshot.bed_target),
        or_unknown(&snapshot.nozzle_diameter),
        snapshot.spool_material.as_deref().unwrap_or("aucun"),
    )
}
