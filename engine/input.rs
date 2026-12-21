use sdl3::event::{Event, WindowEvent};
use serde_json::{Value, json};

pub fn translate(event: &Event) -> Option<Value> {
    use Event::*;
    let button =
        |down: bool, code: String| json!({"kind":if down {"Down"} else {"Up"}, "code":code});
    Some(match event {
        KeyDown {
            scancode: Some(k),
            repeat: false,
            ..
        } => button(true, format!("Key.{k:?}")),
        KeyUp {
            scancode: Some(k), ..
        } => button(false, format!("Key.{k:?}")),
        MouseButtonDown { mouse_btn, .. } | MouseButtonUp { mouse_btn, .. } => button(
            matches!(event, MouseButtonDown { .. }),
            format!("Mouse.{mouse_btn:?}"),
        ),
        MouseMotion {
            x, y, xrel, yrel, ..
        } => json!({"kind":"Move","x":x,"y":y,"dx":xrel,"dy":yrel}),
        MouseWheel { x, y, .. } => json!({"kind":"Wheel","x":x,"y":y}),
        TextInput { text, .. } => json!({"kind":"Text","text":text}),
        GamepadButtonDown {
            which, button: b, ..
        }
        | GamepadButtonUp {
            which, button: b, ..
        } => button(
            matches!(event, GamepadButtonDown { .. }),
            format!("Pad.{which}.{b:?}"),
        ),
        GamepadAxisMotion {
            which, axis, value, ..
        } => {
            json!({"kind":"Axis","code":format!("Pad.{which}.{axis:?}"),"value":(*value as f32/32767.).max(-1.)})
        }
        GamepadAdded { which, .. } | GamepadRemoved { which, .. } => {
            json!({"kind":if matches!(event,GamepadAdded{..}) {"Connected"} else {"Disconnected"},"code":format!("Pad.{which}")})
        }
        FingerDown {
            touch_id,
            finger_id,
            x,
            y,
            pressure,
            ..
        }
        | FingerUp {
            touch_id,
            finger_id,
            x,
            y,
            pressure,
            ..
        }
        | FingerMotion {
            touch_id,
            finger_id,
            x,
            y,
            pressure,
            ..
        }
        | FingerCanceled {
            touch_id,
            finger_id,
            x,
            y,
            pressure,
            ..
        } => {
            json!({"kind":match event {FingerDown{..}=>"TouchDown",FingerMotion{..}=>"TouchMove",_=>"TouchUp"},
                   "code":format!("Touch.{touch_id}.{finger_id}"),"x":x,"y":y,"pressure":pressure})
        }
        Window {
            win_event: WindowEvent::FocusLost,
            ..
        } => json!({"kind":"Blur"}),
        _ => return None,
    })
}
