//! Operator-owned synthetic demonstration; no user-provided source or bind address.

use std::io;

use absoluta_server::http::serve_domain_fixture;
use tokio::sync::oneshot;

#[tokio::main]
async fn main() -> io::Result<()> {
    let (ready, addr) = oneshot::channel();
    let (stop, shutdown) = oneshot::channel();
    let server = tokio::spawn(serve_domain_fixture(ready, shutdown));
    let input = match addr.await {
        Ok(addr) => {
            println!("Experimental Absoluta domain backend: http://{addr}");
            println!(
                "GET /health; POST /produto, /catalogo, /consulta, /resultado, /estoque, /produtos/criar, /produtos/listar, /produtos/atualizar, /produtos/excluir"
            );
            println!("Press Enter to stop.");
            let input = tokio::task::spawn_blocking(|| {
                let mut line = String::new();
                io::stdin().read_line(&mut line)
            })
            .await;
            let _ = stop.send(());
            input.map_err(io::Error::other).and_then(|result| result)
        }
        Err(_) => {
            drop(stop);
            Ok(0)
        }
    };
    let result = server.await.map_err(io::Error::other)?;
    input?;
    result
}
