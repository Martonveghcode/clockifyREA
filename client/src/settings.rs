use super::{api, class, disabled, el, set_val, spawn_local, text, val};
use serde_json::{json, Value};

const PROVIDER: &str = "/api/voice/provider";
const INPUTS: [(&str, &str); 4] = [
    ("transcription-ffmpeg", "ffmpeg_path"),
    ("transcription-model", "model_path"),
    ("transcription-compute", "compute"),
    ("transcription-language", "language"),
];

fn set_busy(busy: bool) {
    let fields = el("transcription-fields");
    if busy {
        let _ = fields.set_attribute("disabled", "");
    } else {
        let _ = fields.remove_attribute("disabled");
    }
    disabled("transcription-save", busy);
}

fn fill(data: &Value) {
    for (id, key) in INPUTS {
        set_val(id, data[key].as_str().unwrap_or_default());
    }
}

fn status(message: &str, error: bool) {
    text("transcription-status", message);
    class(&el("transcription-status"), "error", error);
}

pub(super) fn open() {
    set_busy(true);
    status("", false);
    spawn_local(async {
        match api(PROVIDER, "GET", None).await {
            Ok(data) => {
                fill(&data);
                set_busy(false);
            }
            Err(error) => status(&error, true),
        }
    });
}

pub(super) fn save() {
    if el("transcription-fields").has_attribute("disabled") {
        return;
    }
    let payload = json!({
        "ffmpeg_path": val("transcription-ffmpeg"),
        "model_path": val("transcription-model"),
        "compute": val("transcription-compute"),
        "language": val("transcription-language")
    });
    set_busy(true);
    status("", false);
    spawn_local(async move {
        match api(PROVIDER, "PUT", Some(payload)).await {
            Ok(data) => {
                fill(&data);
                status("Settings saved", false);
            }
            Err(error) => status(&error, true),
        }
        set_busy(false);
    });
}
