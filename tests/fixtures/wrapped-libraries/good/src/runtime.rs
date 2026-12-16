// The runtime names tokio, where it may.
use tokio::sync::mpsc;
// tokio:: in a comment is not a use.
fn spawn() { tokio::spawn(async {}); }
