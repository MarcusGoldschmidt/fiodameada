use anyhow::Context;

pub struct ShutdownSignals {
    #[cfg(unix)]
    sigint: tokio::signal::unix::Signal,
    #[cfg(unix)]
    sigterm: tokio::signal::unix::Signal,
    #[cfg(not(unix))]
    rx: tokio::sync::mpsc::Receiver<()>,
}

impl ShutdownSignals {
    pub fn new() -> anyhow::Result<Self> {
        #[cfg(unix)]
        {
            use tokio::signal::unix::{signal, SignalKind};

            let sigint = signal(SignalKind::interrupt()).context("failed to register SIGINT handler")?;
            let sigterm = signal(SignalKind::terminate()).context("failed to register SIGTERM handler")?;
            Ok(Self { sigint, sigterm })
        }

        #[cfg(not(unix))]
        {
            let (tx, rx) = tokio::sync::mpsc::channel(1);
            tokio::spawn(async move {
                if tokio::signal::ctrl_c().await.is_ok() {
                    let _ = tx.send(()).await;
                }
            });
            Ok(Self { rx })
        }
    }

    pub async fn recv(&mut self) -> Option<()> {
        #[cfg(unix)]
        {
            tokio::select! {
                _ = self.sigint.recv() => Some(()),
                _ = self.sigterm.recv() => Some(()),
            }
        }

        #[cfg(not(unix))]
        {
            self.rx.recv().await
        }
    }
}
