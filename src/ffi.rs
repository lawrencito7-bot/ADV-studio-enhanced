//! Las funciones de libobs (OBS 33) que usa el programa, cargadas de `obs.dll` al arrancar.
//! Las firmas salen de las cabeceras de OBS 33, las mismas que usa `pylibobs` 33.0.0.2.

use libloading::Library;
use std::ffi::{c_char, c_int, c_void};
use std::path::Path;

/// Cualquier objeto de libobs (fuente, escena, salida...). libobs es su dueño y cuenta las referencias.
pub type Obj = *mut c_void;
pub type DrawFn = unsafe extern "C" fn(param: *mut c_void, cx: u32, cy: u32);

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

#[repr(C)]
pub struct VideoInfo {
    pub graphics_module: *const c_char,
    pub fps_num: u32,
    pub fps_den: u32,
    pub base_width: u32,
    pub base_height: u32,
    pub output_width: u32,
    pub output_height: u32,
    pub output_format: c_int,
    pub adapter: u32,
    pub gpu_conversion: bool,
    pub colorspace: c_int,
    pub range: c_int,
    pub scale_type: c_int,
}

#[repr(C)]
pub struct AudioInfo {
    pub samples_per_sec: u32,
    pub speakers: c_int,
}

/// `struct gs_init_data` tal como es en Windows (la ventana es un solo puntero, el HWND).
#[repr(C)]
pub struct InitData {
    pub hwnd: *mut c_void,
    pub cx: u32,
    pub cy: u32,
    pub num_backbuffers: u32,
    pub format: c_int,
    pub zsformat: c_int,
    pub adapter: u32,
}

/// `struct audio_data`: un puntero por canal (float de 32 bits) y cuántas muestras trae cada uno.
#[repr(C)]
pub struct AudioData {
    pub data: [*const f32; 8],
    pub frames: u32,
    pub timestamp: u64,
}

/// `struct video_data`: un cuadro ya dibujado (aquí siempre se pide en BGRA: un solo plano).
#[repr(C)]
pub struct VideoData {
    pub data: [*const u8; 8],
    pub linesize: [u32; 8],
    pub timestamp: u64,
}

#[repr(C)]
pub struct Escala {
    pub format: c_int,
    pub width: u32,
    pub height: u32,
    pub range: c_int,
    pub colorspace: c_int,
}

/// `calldata_t`: los parámetros de una orden con nombre ("save", "add_chapter"...).
#[repr(C)]
pub struct CallData {
    pub stack: *mut u8,
    pub size: usize,
    pub capacity: usize,
    pub fixed: bool,
}

/// El principio de `struct obs_source_info`: lo que hace falta para registrar una fuente que solo entrega audio.
#[repr(C)]
pub struct SourceInfo {
    pub id: *const c_char,
    pub tipo: c_int,
    pub output_flags: u32,
    pub get_name: unsafe extern "C" fn(*mut c_void) -> *const c_char,
    pub create: unsafe extern "C" fn(Obj, Obj) -> *mut c_void,
    pub destroy: unsafe extern "C" fn(*mut c_void),
}

/// `struct obs_source_audio`: audio que entra al motor desde el programa.
#[repr(C)]
pub struct SourceAudio {
    pub data: [*const u8; 8],
    pub frames: u32,
    pub speakers: c_int,
    pub format: c_int,
    pub samples_per_sec: u32,
    pub timestamp: u64,
}

pub type CuadroFn = unsafe extern "C" fn(param: *mut c_void, cuadro: *mut VideoData);
pub type SenalFn = unsafe extern "C" fn(param: *mut c_void, datos: *mut CallData);
pub type RegistroFn = unsafe extern "C" fn(nivel: c_int, formato: *const c_char, valores: *mut c_void, param: *mut c_void);
pub type CapturaFn = unsafe extern "C" fn(param: *mut c_void, fuente: Obj, audio: *const AudioData, silencio: bool);
pub type MezclaFn = unsafe extern "C" fn(param: *mut c_void, mezcla: usize, audio: *const AudioData);

macro_rules! api {
    ($($name:ident($($t:ty),*) $(-> $r:ty)?;)*) => {
        #[allow(dead_code)]
        pub struct Api {
            $(pub $name: unsafe extern "C" fn($($t),*) $(-> $r)?,)*
            _lib: Library,
        }

        impl Api {
            /// # Safety
            /// `dll` debe ser el libobs 33 del paquete del programa.
            pub unsafe fn cargar(dll: &Path) -> Result<Self, String> {
                unsafe {
                    let lib = Library::new(dll).map_err(|e| format!("No se pudo abrir {}: {e}", dll.display()))?;
                    $(let $name = *lib
                        .get::<unsafe extern "C" fn($($t),*) $(-> $r)?>(concat!(stringify!($name), "\0").as_bytes())
                        .map_err(|e| format!("El motor no trae {}: {e}", stringify!($name)))?;)*
                    Ok(Self { $($name,)* _lib: lib })
                }
            }
        }
    };
}

api! {
    obs_startup(*const c_char, *const c_char, *mut c_void) -> bool;
    obs_shutdown();
    obs_get_version() -> u32;
    obs_get_version_string() -> *const c_char;
    obs_add_data_path(*const c_char);
    obs_reset_video(*mut VideoInfo) -> c_int;
    obs_reset_audio(*const AudioInfo) -> bool;
    obs_open_module(*mut Obj, *const c_char, *const c_char) -> c_int;
    obs_init_module(Obj) -> bool;
    obs_post_load_modules();
    obs_set_output_source(u32, Obj);
    obs_get_video() -> Obj;
    obs_get_audio() -> Obj;
    obs_enter_graphics();
    obs_leave_graphics();
    obs_wait_for_destroy_queue() -> bool;
    obs_get_active_fps() -> f64;
    obs_get_average_frame_time_ns() -> u64;
    obs_enum_input_types(usize, *mut *const c_char) -> bool;
    obs_enum_encoder_types(usize, *mut *const c_char) -> bool;
    obs_enum_filter_types(usize, *mut *const c_char) -> bool;
    obs_get_source_output_flags(*const c_char) -> u32;
    obs_source_get_display_name(*const c_char) -> *const c_char;
    obs_register_source_s(*const SourceInfo, usize);
    obs_source_output_audio(Obj, *const SourceAudio);
    obs_add_raw_video_callback2(*const Escala, u32, CuadroFn, *mut c_void);
    obs_remove_raw_video_callback(CuadroFn, *mut c_void);
    base_set_log_handler(RegistroFn, *mut c_void);
    bfree(*mut c_void);
    obs_set_audio_monitoring_device(*const c_char, *const c_char) -> bool;

    obs_data_create_from_json(*const c_char) -> Obj;
    obs_data_release(Obj);
    obs_data_get_json(Obj) -> *const c_char;
    obs_data_get_json_with_defaults(Obj) -> *const c_char;

    obs_source_create(*const c_char, *const c_char, Obj, Obj) -> Obj;
    obs_source_create_private(*const c_char, *const c_char, Obj) -> Obj;
    obs_source_release(Obj);
    obs_source_get_name(Obj) -> *const c_char;
    obs_source_inc_showing(Obj);
    obs_source_dec_showing(Obj);
    obs_source_video_render(Obj);
    obs_source_update(Obj, Obj);
    obs_source_get_width(Obj) -> u32;
    obs_source_get_height(Obj) -> u32;
    obs_source_get_output_flags(Obj) -> u32;
    obs_source_get_settings(Obj) -> Obj;
    obs_source_filter_add(Obj, Obj);
    obs_source_filter_remove(Obj, Obj);
    obs_source_filter_set_index(Obj, Obj, usize);
    obs_source_set_enabled(Obj, bool);
    obs_source_set_volume(Obj, f32);
    obs_source_set_muted(Obj, bool);
    obs_source_set_audio_mixers(Obj, u32);
    obs_source_set_monitoring_type(Obj, c_int);
    obs_source_get_flags(Obj) -> u32;
    obs_source_set_flags(Obj, u32);
    obs_source_get_speaker_layout(Obj) -> c_int;
    obs_source_add_audio_capture_callback(Obj, CapturaFn, *mut c_void);
    obs_source_remove_audio_capture_callback(Obj, CapturaFn, *mut c_void);
    obs_add_raw_audio_callback(usize, *const c_void, MezclaFn, *mut c_void);
    obs_remove_raw_audio_callback(usize, MezclaFn, *mut c_void);
    obs_source_media_play_pause(Obj, bool);
    obs_source_media_restart(Obj);
    obs_source_media_get_duration(Obj) -> i64;
    obs_source_media_get_time(Obj) -> i64;
    obs_source_media_set_time(Obj, i64);
    obs_source_media_get_state(Obj) -> c_int;
    obs_source_properties(Obj) -> Obj;
    obs_properties_get(Obj, *const c_char) -> Obj;
    obs_properties_destroy(Obj);
    obs_properties_first(Obj) -> Obj;
    obs_property_next(*mut Obj) -> bool;
    obs_property_name(Obj) -> *const c_char;
    obs_property_description(Obj) -> *const c_char;
    obs_property_long_description(Obj) -> *const c_char;
    obs_property_get_type(Obj) -> c_int;
    obs_property_visible(Obj) -> bool;
    obs_property_enabled(Obj) -> bool;
    obs_property_int_min(Obj) -> c_int;
    obs_property_int_max(Obj) -> c_int;
    obs_property_int_step(Obj) -> c_int;
    obs_property_int_suffix(Obj) -> *const c_char;
    obs_property_float_min(Obj) -> f64;
    obs_property_float_max(Obj) -> f64;
    obs_property_float_step(Obj) -> f64;
    obs_property_float_suffix(Obj) -> *const c_char;
    obs_property_text_type(Obj) -> c_int;
    obs_property_path_type(Obj) -> c_int;
    obs_property_list_format(Obj) -> c_int;
    obs_property_list_item_int(Obj, usize) -> i64;
    obs_property_list_item_float(Obj, usize) -> f64;
    obs_property_list_item_bool(Obj, usize) -> bool;
    obs_property_group_type(Obj) -> c_int;
    obs_property_group_content(Obj) -> Obj;
    obs_property_button_clicked(Obj, Obj) -> bool;
    obs_property_list_item_count(Obj) -> usize;
    obs_property_list_item_name(Obj, usize) -> *const c_char;
    obs_property_list_item_string(Obj, usize) -> *const c_char;
    obs_property_list_item_disabled(Obj, usize) -> bool;

    obs_scene_create_private(*const c_char) -> Obj;
    obs_scene_release(Obj);
    obs_scene_get_source(Obj) -> Obj;
    obs_scene_add(Obj, Obj) -> Obj;
    obs_sceneitem_set_alignment(Obj, u32);
    obs_sceneitem_set_bounds_type(Obj, c_int);
    obs_sceneitem_set_bounds_alignment(Obj, u32);
    obs_sceneitem_set_bounds(Obj, *const Vec2);
    obs_sceneitem_set_pos(Obj, *const Vec2);
    obs_sceneitem_set_scale(Obj, *const Vec2);
    obs_sceneitem_set_visible(Obj, bool);
    obs_sceneitem_set_order_position(Obj, c_int);
    obs_sceneitem_remove(Obj);

    obs_transition_start(Obj, c_int, u32, Obj) -> bool;
    obs_transition_set(Obj, Obj);
    obs_transition_clear(Obj);
    obs_transition_set_size(Obj, u32, u32);

    obs_video_encoder_create(*const c_char, *const c_char, Obj, Obj) -> Obj;
    obs_audio_encoder_create(*const c_char, *const c_char, Obj, usize, Obj) -> Obj;
    obs_encoder_set_video(Obj, Obj);
    obs_encoder_set_audio(Obj, Obj);
    obs_encoder_release(Obj);
    obs_output_create(*const c_char, *const c_char, Obj, Obj) -> Obj;
    obs_output_release(Obj);
    obs_output_set_video_encoder(Obj, Obj);
    obs_output_set_audio_encoder(Obj, Obj, usize);
    obs_output_start(Obj) -> bool;
    obs_output_stop(Obj);
    obs_output_force_stop(Obj);
    obs_output_active(Obj) -> bool;
    obs_output_get_last_error(Obj) -> *const c_char;
    obs_output_get_frames_dropped(Obj) -> c_int;
    obs_output_get_total_frames(Obj) -> c_int;
    obs_output_get_total_bytes(Obj) -> u64;
    obs_output_get_congestion(Obj) -> f32;
    obs_output_reconnecting(Obj) -> bool;
    obs_output_get_proc_handler(Obj) -> Obj;
    obs_output_get_signal_handler(Obj) -> Obj;
    signal_handler_connect(Obj, *const c_char, SenalFn, *mut c_void);
    signal_handler_disconnect(Obj, *const c_char, SenalFn, *mut c_void);
    proc_handler_call(Obj, *const c_char, *mut CallData) -> bool;
    calldata_get_string(*const CallData, *const c_char, *mut *const c_char) -> bool;
    calldata_get_data(*const CallData, *const c_char, *mut c_void, usize) -> bool;
    calldata_set_data(*mut CallData, *const c_char, *const c_void, usize);
    obs_output_set_reconnect_settings(Obj, c_int, c_int);
    obs_output_set_service(Obj, Obj);
    obs_service_create(*const c_char, *const c_char, Obj, Obj) -> Obj;
    obs_service_release(Obj);

    obs_display_create(*const InitData, u32) -> Obj;
    obs_display_destroy(Obj);
    obs_display_resize(Obj, u32, u32);
    obs_display_set_enabled(Obj, bool);
    obs_display_add_draw_callback(Obj, DrawFn, *mut c_void);
    obs_display_remove_draw_callback(Obj, DrawFn, *mut c_void);
    obs_render_main_texture();
    gs_set_viewport(c_int, c_int, c_int, c_int);
    gs_ortho(f32, f32, f32, f32, f32, f32);
    gs_projection_push();
    gs_projection_pop();
    obs_get_base_effect(c_int) -> Obj;
    gs_effect_get_param_by_name(Obj, *const c_char) -> Obj;
    gs_effect_set_color(Obj, u32);
    gs_effect_loop(Obj, *const c_char) -> bool;
    gs_draw_sprite(Obj, u32, u32, u32);
    gs_matrix_push();
    gs_matrix_pop();
    gs_matrix_translate3f(f32, f32, f32);
}
