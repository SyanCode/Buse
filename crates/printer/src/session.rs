//! Keeps one connection to a printer, and opens it again when it drops.

use std::time::Duration;

use rumqttc::{
    AsyncClient, Event, MqttOptions, Packet, QoS, SubscribeReasonCode, TlsConfiguration, Transport,
};
use serde::Serialize;
use serde_json::Value;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep_until};

use crate::access_code::AccessCode;
use crate::command::{Command, Outcome};
use crate::discovery;
use crate::state::{PrinterState, Reports};
use crate::status::{MAX_MESSAGE, ReadRequest, StatusError};
use crate::tls::PrinterTls;
use crate::{Target, USER};

const FIRST_RETRY: Duration = Duration::from_secs(1);
const LAST_RETRY: Duration = Duration::from_secs(30);
const ANSWER_TIMEOUT: Duration = Duration::from_secs(10);
/// A live printer reports on its own. After this silence the connection is opened again, which
/// also asks for a full report.
const SILENCE_LIMIT: Duration = Duration::from_secs(90);
/// After this many failures in a row, look for the printer at another address.
const SEARCH_AFTER: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Link {
    Connecting,
    Online,
    Lost,
    /// Final: trying again with the same code would only repeat a failed login.
    CodeRefused,
    /// Final: the device at this address is not the expected printer.
    WrongPrinter,
}

#[derive(Clone, Debug)]
pub struct Update {
    pub link: Link,
    pub state: Option<PrinterState>,
    /// When the last message arrived.
    pub heard_at: Option<Instant>,
    pub host: std::net::Ipv4Addr,
}

struct Order {
    command: Command,
    reply: oneshot::Sender<Outcome>,
}

/// Stops when dropped. The print, if any, goes on.
pub struct Session {
    updates: watch::Receiver<Update>,
    orders: mpsc::Sender<Order>,
    task: JoinHandle<()>,
}

impl Drop for Session {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Session {
    pub fn start(target: Target, tls: PrinterTls, code: AccessCode) -> Self {
        let (publisher, updates) = watch::channel(Update {
            link: Link::Connecting,
            state: None,
            heard_at: None,
            host: target.host,
        });
        let (orders, inbox) = mpsc::channel(8);
        let worker = Worker {
            target,
            tls,
            code,
            publisher,
            inbox,
            sequence: 0,
        };
        Self {
            updates,
            orders,
            task: tokio::spawn(worker.run()),
        }
    }

    pub fn updates(&self) -> watch::Receiver<Update> {
        self.updates.clone()
    }

    /// Sends a command once and waits for the printer's answer.
    pub async fn send(&self, command: Command) -> Outcome {
        if self.updates.borrow().link != Link::Online {
            return Outcome::NotConnected;
        }
        let (reply, answer) = oneshot::channel();
        if self.orders.send(Order { command, reply }).await.is_err() {
            return Outcome::NotConnected;
        }
        answer.await.unwrap_or(Outcome::Unconfirmed)
    }
}

struct Worker {
    target: Target,
    tls: PrinterTls,
    code: AccessCode,
    publisher: watch::Sender<Update>,
    inbox: mpsc::Receiver<Order>,
    sequence: u64,
}

struct Pending {
    order: Order,
    sequence: String,
    deadline: Instant,
}

impl Worker {
    async fn run(mut self) {
        let mut retry = FIRST_RETRY;
        let mut failures = 0;
        loop {
            let started = Instant::now();
            // The state, once known, stays visible with its age while the link is down.
            let end = match self.tls.verify_identity(&self.target).await {
                Err(error) if PrinterTls::is_wrong_printer(&error) => Some(Link::WrongPrinter),
                Err(_) => None,
                Ok(()) => match self.connect().await {
                    StatusError::CodeRefused => Some(Link::CodeRefused),
                    StatusError::Connection(_) => None,
                },
            };
            // Another printer can take over an address: look for ours before giving up.
            if end == Some(Link::WrongPrinter) && self.search().await {
                continue;
            }
            self.set_link(end.unwrap_or(Link::Lost));
            if end.is_some() {
                return;
            }
            if started.elapsed() > LAST_RETRY {
                retry = FIRST_RETRY;
                failures = 0;
            }
            failures += 1;
            if failures >= SEARCH_AFTER {
                self.search().await;
            }
            self.refuse_orders_until(Instant::now() + retry).await;
            retry = (retry * 2).min(LAST_RETRY);
        }
    }

    fn set_link(&self, link: Link) {
        self.publisher.send_if_modified(|update| {
            let changed = update.link != link;
            update.link = link;
            changed
        });
    }

    async fn refuse_orders_until(&mut self, deadline: Instant) {
        loop {
            tokio::select! {
                _ = sleep_until(deadline) => return,
                Some(order) = self.inbox.recv() => {
                    let _ = order.reply.send(Outcome::NotConnected);
                }
            }
        }
    }

    /// Finds the printer by its serial number. Returns whether its address changed.
    async fn search(&mut self) -> bool {
        let Ok(found) = discovery::listen(discovery::LISTEN_FOR).await else {
            return false;
        };
        let ours = found
            .into_iter()
            .find(|found| found.serial == self.target.serial && found.host != self.target.host);
        let Some(ours) = ours else {
            return false;
        };
        self.target.host = ours.host;
        self.publisher.send_modify(|update| update.host = ours.host);
        true
    }

    /// Runs one connection until it ends.
    async fn connect(&mut self) -> StatusError {
        let id = format!("buse-{}-{}", std::process::id(), self.target.serial);
        let mut options =
            MqttOptions::new(id, self.target.host.to_string(), self.target.ports.mqtt);
        options.set_credentials(USER, self.code.expose());
        options.set_keep_alive(Duration::from_secs(20));
        options.set_max_packet_size(MAX_MESSAGE, MAX_MESSAGE);
        options.set_transport(Transport::tls_with_config(TlsConfiguration::Rustls(
            self.tls.config(),
        )));
        let (client, mut events) = AsyncClient::new(options, 16);
        let report = format!("device/{}/report", self.target.serial);
        let request = format!("device/{}/request", self.target.serial);
        if let Err(error) = client.try_subscribe(report, QoS::AtMostOnce) {
            return StatusError::Connection(error.to_string());
        }

        let mut reports = Reports::default();
        let mut pending: Option<Pending> = None;
        let mut silence = Instant::now() + SILENCE_LIMIT;
        loop {
            let answer_deadline = pending
                .as_ref()
                .map_or_else(|| Instant::now() + SILENCE_LIMIT, |order| order.deadline);
            tokio::select! {
                event = events.poll() => match event {
                    Err(error) => {
                        if let Some(pending) = pending {
                            let _ = pending.order.reply.send(Outcome::Unconfirmed);
                        }
                        return error.into();
                    }
                    Ok(Event::Incoming(Packet::SubAck(ack))) => {
                        if ack.return_codes.contains(&SubscribeReasonCode::Failure) {
                            return StatusError::Connection("subscription refused".into());
                        }
                        let payload = ReadRequest::FullState.payload().to_string();
                        if let Err(error) =
                            client.try_publish(&request, QoS::AtMostOnce, false, payload)
                        {
                            return StatusError::Connection(error.to_string());
                        }
                    }
                    Ok(Event::Incoming(Packet::Publish(message))) => {
                        let Ok(message) = serde_json::from_slice::<Value>(&message.payload) else {
                            continue;
                        };
                        silence = Instant::now() + SILENCE_LIMIT;
                        if let Some(waiting) = pending.take() {
                            match waiting.order.command.answer(&waiting.sequence, &message) {
                                Some(outcome) => {
                                    let _ = waiting.order.reply.send(outcome);
                                }
                                None => pending = Some(waiting),
                            }
                        }
                        if let Some(state) = reports.apply(&message) {
                            self.publisher.send_modify(|update| {
                                update.link = Link::Online;
                                update.state = Some(state);
                                update.heard_at = Some(Instant::now());
                            });
                        }
                    }
                    Ok(_) => {}
                },
                Some(order) = self.inbox.recv(), if pending.is_none() => {
                    self.sequence += 1;
                    let sequence = self.sequence.to_string();
                    let payload = order.command.payload(&sequence).to_string();
                    if client.try_publish(&request, QoS::AtMostOnce, false, payload).is_err() {
                        let _ = order.reply.send(Outcome::NotConnected);
                        continue;
                    }
                    pending = Some(Pending {
                        order,
                        sequence,
                        deadline: Instant::now() + ANSWER_TIMEOUT,
                    });
                }
                _ = sleep_until(answer_deadline), if pending.is_some() => {
                    if let Some(pending) = pending.take() {
                        let _ = pending.order.reply.send(Outcome::Unconfirmed);
                    }
                }
                _ = sleep_until(silence) => {
                    return StatusError::Connection("no message for too long".into());
                }
            }
        }
    }
}
