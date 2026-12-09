//! A wasi:http (WASI 0.2) component for `greent serve`: `GET /spin/N` computes
//! for N million iterations of a loop and `GET /fib/N` a recursive Fibonacci
//! number (mostly calls) before they answer; any other path answers at once.
//! Mixing them shows whether long requests delay short ones. `GET /panic`
//! traps, after computing for a while when given `/panic/N` (as `/spin/N`).

use std::io::Write as _;

use wasip2::http::types::{Fields, IncomingRequest, OutgoingBody, OutgoingResponse, ResponseOutparam};

wasip2::http::proxy::export!(Spin);

struct Spin;

const ITERATIONS_PER_UNIT: u64 = 1_000_000;

fn spin(units: u64) -> u64 {
    let mut x: u64 = 1;
    for _ in 0..units * ITERATIONS_PER_UNIT {
        x = std::hint::black_box(x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407));
    }
    x
}

fn fib(n: u64) -> u64 {
    if n < 2 { n } else { fib(std::hint::black_box(n - 1)) + fib(std::hint::black_box(n - 2)) }
}

impl wasip2::exports::http::incoming_handler::Guest for Spin {
    fn handle(request: IncomingRequest, response_out: ResponseOutparam) {
        let path = request.path_with_query().unwrap_or_default();
        let arg = |prefix: &str| path.strip_prefix(prefix).and_then(|n| n.parse().ok());
        if path.starts_with("/panic") {
            spin(arg("/panic/").unwrap_or(0));
            panic!("asked to");
        }
        let result = match (arg("/spin/"), arg("/fib/")) {
            (Some(units), _) => spin(units),
            (_, Some(n)) => fib(n),
            _ => spin(0),
        };
        let body_text = format!("{result}\n");
        let resp = OutgoingResponse::new(Fields::new());
        let body = resp.body().unwrap();
        ResponseOutparam::set(response_out, Ok(resp));
        let mut out = body.write().unwrap();
        out.write_all(body_text.as_bytes()).unwrap();
        out.flush().unwrap();
        drop(out);
        OutgoingBody::finish(body, None).unwrap();
    }
}

// The proxy world has no main; a bin target needs one.
fn main() {}
