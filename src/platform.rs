//! Android-koppelingen via JNI (meldingen, alarmen, links). Op desktop no-op.

use jni::objects::{JClass, JObject, JString, JValue};
use jni::{JNIEnv, JavaVM};
use std::sync::OnceLock;

static ANDROID: OnceLock<(usize, usize)> = OnceLock::new();

pub fn set_android(vm: usize, activity: usize) {
    let _ = ANDROID.set((vm, activity));
}

fn notifier<'a>(env: &mut JNIEnv<'a>, activity: &JObject) -> jni::errors::Result<JClass<'a>> {
    let loader = env
        .call_method(activity, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?
        .l()?;
    let name = env.new_string("nl.tim.dartscheme.Notifier")?;
    let cls = env
        .call_method(&loader, "loadClass", "(Ljava/lang/String;)Ljava/lang/Class;", &[JValue::Object(&name)])?
        .l()?;
    Ok(JClass::from(cls))
}

fn with_notifier(f: impl FnOnce(&mut JNIEnv, &JObject, &JClass) -> jni::errors::Result<()>) {
    let Some(&(vm, act)) = ANDROID.get() else { return };
    let Ok(vm) = (unsafe { JavaVM::from_raw(vm as *mut jni::sys::JavaVM) }) else { return };
    let Ok(mut env) = vm.attach_current_thread() else { return };
    let activity = unsafe { JObject::from_raw(act as jni::sys::jobject) };
    let res = match notifier(&mut env, &activity) {
        Ok(cls) => f(&mut env, &activity, &cls),
        Err(e) => Err(e),
    };
    if let Err(e) = res {
        log::warn!("jni: {e}");
        if env.exception_check().unwrap_or(false) {
            let _ = env.exception_describe();
            let _ = env.exception_clear();
        }
    }
}

/// Plan de achtergrondcontrole over `delay_ms` milliseconden.
pub fn schedule_check(delay_ms: i64) {
    with_notifier(|env, act, cls| {
        env.call_static_method(
            cls,
            "scheduleCheck",
            "(Landroid/content/Context;J)V",
            &[JValue::Object(act), JValue::Long(delay_ms)],
        )?;
        Ok(())
    });
}

pub fn cancel_check() {
    with_notifier(|env, act, cls| {
        env.call_static_method(cls, "cancelCheck", "(Landroid/content/Context;)V", &[JValue::Object(act)])?;
        Ok(())
    });
}

pub fn open_url(url: &str) {
    if ANDROID.get().is_none() {
        log::info!("open {url}");
        return;
    }
    let url = url.to_string();
    with_notifier(move |env, act, cls| {
        let u = env.new_string(&url)?;
        env.call_static_method(
            cls,
            "openUrl",
            "(Landroid/app/Activity;Ljava/lang/String;)V",
            &[JValue::Object(act), JValue::Object(&u)],
        )?;
        Ok(())
    });
}

pub fn open_viaplay() {
    if ANDROID.get().is_none() {
        log::info!("open Viaplay");
        return;
    }
    with_notifier(|env, act, cls| {
        env.call_static_method(cls, "openViaplay", "(Landroid/app/Activity;)V", &[JValue::Object(act)])?;
        Ok(())
    });
}

pub fn version_code() -> i64 {
    let mut code = 0;
    with_notifier(|env, act, cls| {
        code = env
            .call_static_method(cls, "versionCode", "(Landroid/content/Context;)J", &[JValue::Object(act)])?
            .j()?;
        Ok(())
    });
    code
}

pub fn install_apk(path: &str) {
    let path = path.to_string();
    with_notifier(move |env, act, cls| {
        let p = env.new_string(&path)?;
        env.call_static_method(
            cls,
            "installApk",
            "(Landroid/app/Activity;Ljava/lang/String;)V",
            &[JValue::Object(act), JValue::Object(&p)],
        )?;
        Ok(())
    });
}

pub fn update_widget() {
    with_notifier(|env, act, cls| {
        env.call_static_method(cls, "updateWidget", "(Landroid/content/Context;)V", &[JValue::Object(act)])?;
        Ok(())
    });
}

/// Aangeroepen door DartWidget (ook als de app dicht is).
#[no_mangle]
pub extern "system" fn Java_nl_tim_dartscheme_DartWidget_nativeRefresh<'l>(mut env: JNIEnv<'l>, _class: JClass<'l>, dir: JString<'l>) {
    let dir: String = match env.get_string(&dir) {
        Ok(s) => s.into(),
        Err(_) => return,
    };
    let _ = std::panic::catch_unwind(|| crate::core::refresh_for_widget(std::path::Path::new(&dir)));
}

pub fn request_permission() {
    with_notifier(|env, act, cls| {
        env.call_static_method(cls, "requestPermission", "(Landroid/app/Activity;)V", &[JValue::Object(act)])?;
        Ok(())
    });
}

/// Aangeroepen door AlarmReceiver (ook als de app dicht is).
/// Resultaat: [vertraging_sec, (id, titel, tekst, live)*]
#[no_mangle]
pub extern "system" fn Java_nl_tim_dartscheme_AlarmReceiver_nativeCheck<'l>(
    mut env: JNIEnv<'l>,
    _class: JClass<'l>,
    dir: JString<'l>,
    widgets: jni::sys::jboolean,
) -> jni::sys::jobjectArray {
    let dir: String = match env.get_string(&dir) {
        Ok(s) => s.into(),
        Err(_) => return std::ptr::null_mut(),
    };
    let (delay, notes) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        crate::core::check(std::path::Path::new(&dir), widgets != 0)
    }))
    .unwrap_or((900, vec![]));
    let mut v = vec![delay.to_string()];
    for n in notes {
        v.push(n.id.to_string());
        v.push(n.title);
        if n.cancel {
            v.push(String::new());
            v.push("4".into());
            continue;
        }
        if let Some(short) = n.ongoing {
            v.push(format!("{}\u{1}{}", n.body, short));
            v.push("3".into());
            continue;
        }
        v.push(n.body);
        v.push(if n.watch { "2".into() } else if n.live { "1".into() } else { "0".into() });
    }
    let build = |env: &mut JNIEnv<'l>| -> jni::errors::Result<jni::sys::jobjectArray> {
        let arr = env.new_object_array(v.len() as i32, "java/lang/String", JObject::null())?;
        for (i, s) in v.iter().enumerate() {
            let js = env.new_string(s)?;
            env.set_object_array_element(&arr, i as i32, js)?;
        }
        Ok(arr.into_raw())
    };
    build(&mut env).unwrap_or(std::ptr::null_mut())
}
