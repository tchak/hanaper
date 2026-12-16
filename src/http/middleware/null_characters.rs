use laravel::http::{Next, Request, Response, middleware};
use serde_json::Value;

/// Left as they are typed, as `TrimStrings` leaves them: they are hashed, never stored as a text.
const PASSWORD_FIELDS: [&str; 3] = ["password", "password_confirmation", "current_password"];

/// Takes the null characters out of the input, and finds nothing at a path that has one. They are
/// valid in a request but PostgreSQL refuses them, in a text as in JSON.
#[middleware]
pub async fn strip_null_characters(mut request: Request, next: Next) -> laravel::Result<Response> {
    // The path is no part of the input, and is still encoded here.
    if request.path().contains("%00") {
        return Err(laravel::abort(404));
    }

    request.transform_input(|input| {
        input
            .iter_mut()
            .filter(|(field, _)| !PASSWORD_FIELDS.contains(&field.as_str()))
            .for_each(|(_, value)| strip(value));
    });

    Ok(next.run(request).await)
}

fn strip(value: &mut Value) {
    match value {
        Value::String(text) => text.retain(|character| character != '\0'),
        Value::Array(items) => items.iter_mut().for_each(strip),
        Value::Object(fields) => fields.values_mut().for_each(strip),
        _ => {}
    }
}
