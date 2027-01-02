//! Las funciones de libobs (OBS 33) que usa el programa, cargadas de `obs.dll` al arrancar.
//! Las firmas salen de las cabeceras de OBS 33, las mismas que usa `pylibobs` 33.0.0.2.

use libloading::Library;
use std::ffi::{c_char, c_int, c_longlong, c_void};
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

    obs_data_create() -> Obj;
    obs_data_release(Obj);
    obs_data_set_string(Obj, *const c_char, *const c_char);
    obs_data_set_int(Obj, *const c_char, c_longlong);

    obs_source_create(*const c_char, *const c_char, Obj, Obj) -> Obj;
    obs_source_create_private(*const c_char, *const c_char, Obj) -> Obj;
    obs_source_release(Obj);
    obs_source_inc_showing(Obj);
    obs_source_dec_showing(Obj);
    obs_source_video_render(Obj);
    obs_source_properties(Obj) -> Obj;
    obs_properties_get(Obj, *const c_char) -> Obj;
    obs_properties_destroy(Obj);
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

    obs_display_create(*const InitData, u32) -> Obj;
    obs_display_destroy(Obj);
    obs_display_resize(Obj, u32, u32);
    obs_display_add_draw_callback(Obj, DrawFn, *mut c_void);
    obs_display_remove_draw_callback(Obj, DrawFn, *mut c_void);
    obs_render_main_texture();
    gs_set_viewport(c_int, c_int, c_int, c_int);
    gs_ortho(f32, f32, f32, f32, f32, f32);
    gs_projection_push();
    gs_projection_pop();
}
