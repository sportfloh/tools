//! Location: the one-shot GPS reading attached to a logged event, and the
//! map link shown for it.

use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;

/// How long to wait for a position before logging the event without one.
const GPS_TIMEOUT_MS: u32 = 10_000;

/// One GPS reading, as attached to an event after it was logged.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct GpsFix {
    pub lat: f64,
    pub lon: f64,
    pub altitude: Option<f64>,
    pub heading: Option<f64>,
    pub speed: Option<f64>,
    pub accuracy: f64,
    pub altitude_accuracy: Option<f64>,
}

/// A high-accuracy position, or `None` if geolocation is unavailable,
/// denied or timed out.
pub(crate) async fn get_gps() -> Option<GpsFix> {
    let window = web_sys::window()?;
    let geo = window.navigator().geolocation().ok()?;
    let promise = js_sys::Promise::new(&mut |resolve, reject| {
        let options = web_sys::PositionOptions::new();
        options.set_enable_high_accuracy(true);
        options.set_timeout(GPS_TIMEOUT_MS);
        // Freed by wasm-bindgen once called; only one of the two ever runs.
        let on_success = Closure::once_into_js(move |pos: JsValue| {
            let _ = resolve.call1(&JsValue::NULL, &pos);
        });
        let on_error = Closure::once_into_js(move |_: JsValue| {
            let _ = reject.call0(&JsValue::NULL);
        });
        let _ = geo.get_current_position_with_error_callback_and_options(
            on_success.unchecked_ref(),
            Some(on_error.unchecked_ref()),
            &options,
        );
    });
    let pos_val = JsFuture::from(promise).await.ok()?;
    // Extract via JS reflection — avoids depending on GeolocationPosition feature gating.
    let coords = js_sys::Reflect::get(&pos_val, &JsValue::from_str("coords")).ok()?;
    let get = |key: &str| js_sys::Reflect::get(&coords, &JsValue::from_str(key)).ok();
    Some(GpsFix {
        lat: get("latitude")?.as_f64()?,
        lon: get("longitude")?.as_f64()?,
        accuracy: get("accuracy")?.as_f64()?,
        altitude: get("altitude").and_then(|v| v.as_f64()),
        altitude_accuracy: get("altitudeAccuracy").and_then(|v| v.as_f64()),
        heading: get("heading").and_then(|v| v.as_f64()),
        speed: get("speed").and_then(|v| v.as_f64()),
    })
}

/// OpenStreetMap link centred on a position (works on every platform, unlike
/// `geo:` URIs, which iOS Safari does not open).
pub(crate) fn map_url(lat: f64, lon: f64) -> String {
    format!("https://www.openstreetmap.org/?mlat={lat:.6}&mlon={lon:.6}#map=17/{lat:.6}/{lon:.6}")
}

#[cfg(test)]
mod tests {
    use super::map_url;

    #[test]
    fn map_url_formats_coordinates() {
        assert_eq!(
            map_url(48.137154, 11.576124),
            "https://www.openstreetmap.org/?mlat=48.137154&mlon=11.576124#map=17/48.137154/11.576124"
        );
    }

    #[test]
    fn map_url_negative_coordinates_and_rounding() {
        assert_eq!(
            map_url(-33.8567844, -151.2152967),
            "https://www.openstreetmap.org/?mlat=-33.856784&mlon=-151.215297#map=17/-33.856784/-151.215297"
        );
    }
}
