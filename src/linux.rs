use futures_util::stream::StreamExt;
use std::convert::TryInto;
use zbus::{Connection, MessageStream, match_rule::MatchRule};

pub fn start(sender: tokio::sync::mpsc::UnboundedSender<bool>) {
    std::thread::spawn(move || {
        let runtime = match tokio::runtime::Runtime::new() {
            Ok(runtime) => runtime,
            Err(error) => {
                log_error!("Could not start Linux screen lock listener: {error}");
                return;
            }
        };

        runtime.block_on(async move {
            let connection = match Connection::session().await {
                Ok(connection) => connection,
                Err(error) => {
                    log_error!("Could not connect to the session D-Bus: {error}");
                    return;
                }
            };

            let rule = "type='signal',interface='org.gnome.ScreenSaver',member='ActiveChanged'";
            let match_rule: MatchRule<'_> = match rule.try_into() {
                Ok(rule) => rule,
                Err(error) => {
                    log_error!("Could not create screen lock D-Bus match rule: {error}");
                    return;
                }
            };
            let mut stream =
                match MessageStream::for_match_rule(match_rule.into_owned(), &connection, None)
                    .await
                {
                    Ok(stream) => stream,
                    Err(error) => {
                        log_error!("Could not subscribe to GNOME screen lock events: {error}");
                        return;
                    }
                };

            log_info!("Listening for GNOME screen lock signals over D-Bus...");
            let mut last_state = None;
            while let Some(message_result) = stream.next().await {
                let is_locked =
                    match message_result.and_then(|message| message.body().deserialize::<bool>()) {
                        Ok(is_locked) => is_locked,
                        Err(error) => {
                            log_error!("Could not read GNOME screen lock signal: {error}");
                            continue;
                        }
                    };

                if last_state != Some(is_locked) {
                    last_state = Some(is_locked);
                    if sender.send(is_locked).is_err() {
                        log_error!("Screen lock event receiver has shut down.");
                        return;
                    }
                }
            }

            log_error!("GNOME screen lock signal stream ended.");
        });
    });
}
