//! Count captured request JSON locally, without pretending to know server billing.
use serde_json::{json, Value};
use std::io::{self, BufRead};
use tokenizers::Tokenizer;

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let tokenizer = Tokenizer::from_bytes(include_bytes!(
        "../src/core/token/assets/deepseek-v4-tokenizer.json"
    ))?;
    for line in io::stdin().lock().lines() {
        let row: Value = serde_json::from_str(&line?)?;
        let mut previous = Vec::new();
        let mut measurements = Vec::new();
        for request in row.as_array().ok_or("expected an array of requests")? {
            let text = request.as_str().ok_or("expected serialized request")?;
            let current = tokenizer.encode(text, false)?.get_ids().to_vec();
            let common = previous
                .iter()
                .zip(&current)
                .take_while(|(a, b)| a == b)
                .count();
            measurements.push(json!({"tokens":current.len(),"prefix":common}));
            previous = current;
        }
        println!("{}", json!(measurements));
    }
    Ok(())
}
