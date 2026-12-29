mod apng;
mod batch_lists;
mod censor;
mod cl_tagger_local;
mod danbooru;
mod dlssnr;
mod gpu;
mod nai;
mod nai_stream;
mod png_meta;
mod quicktag;
mod reference_presets;
mod reverse_tasks;
mod ruyi;
mod store;
mod tavern;
mod update;
mod video;
mod wd_tagger;
mod workspace;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .append_invoke_initialization_script(
            r#"if(location.hostname==="tags.novelai.dev"){try{localStorage.setItem("vueuse-color-scheme","\"light\"")}catch(e){}}"#,
        )
        .setup(|_app| {
            ruyi::start_on_launch();
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            store::settings_get,
            store::settings_save,
            store::history_list,
            store::history_reorder,
            store::history_import_folder,
            store::history_delete,
            store::history_groups_list,
            store::history_group_create,
            store::history_group_rename,
            store::history_group_delete,
            store::history_set_group,
            store::history_arrange_groups,
            store::file_cleaned_images,
            store::copy_numbered_images,
            store::reveal_in_folder,
            store::account_get,
            store::pick_output_dir,
            store::open_output_dir,
            store::read_image_data_url,
            store::library_save_image,
            store::library_delete_image,
            store::sessions_list,
            store::session_upsert,
            store::session_load,
            store::session_delete,
            store::session_new,
            workspace::workspace_save,
            workspace::workspace_load,
            nai::token_verify,
            nai::account_refresh,
            nai::fetch_remote_image,
            nai::translate_text,
            danbooru::danbooru_status,
            danbooru::download_danbooru,
            danbooru::suggest_tags,
            danbooru::danbooru_semantic_search,
            danbooru::lookup_tags,
            danbooru::add_custom_tag,
            danbooru::translate_tag_into_library,
            danbooru::danbooru_browse,
            danbooru::danbooru_online_tags,
            danbooru::danbooru_related_tags,
            danbooru::danbooru_wiki,
            wd_tagger::wd_tag_image,
            wd_tagger::wd_tag_cancel,
            gpu::gpu_detect,
            dlssnr::dlssnr_status,
            dlssnr::dlssnr_install,
            dlssnr::dlssnr_enhance,
            cl_tagger_local::cl_tagger_status,
            cl_tagger_local::cl_tagger_download,
            cl_tagger_local::cl_tagger_open_dir,
            reverse_tasks::reverse_tasks_list,
            reverse_tasks::reverse_task_current,
            reverse_tasks::reverse_task_save,
            reverse_tasks::reverse_task_load,
            reverse_tasks::reverse_task_delete,
            reverse_tasks::reverse_task_new,
            reverse_tasks::reverse_job_image,
            quicktag::quicktag_catalog,
            quicktag::quicktag_search,
            quicktag::quicktag_entry,
            reference_presets::reference_preset_list,
            reference_presets::reference_preset_save,
            reference_presets::reference_preset_delete,
            reference_presets::reference_catalog_load,
            reference_presets::reference_catalog_download,
            nai::generate_txt2img,
            nai::generate_img2img,
            nai::upscale_image,
            nai::augment_image,
            apng::apng_disguise,
            apng::apng_gif,
            apng::apng_cover_webp,
            apng::apng_open_dir,
            apng::apng_clean,
            apng::apng_strip,
            apng::apng_mosaic,
            apng::apng_grain,
            censor::censor_status,
            censor::censor_download,
            censor::censor_open_dir,
            censor::censor_apply,
            censor::censor_save_png,
            apng::apng_restore,
            apng::pick_images,
            apng::pick_image_folder,
            apng::copy_image_files,
            update::app_version,
            update::check_app_update,
            update::open_latest_release,
            update::install_app_update,
            png_meta::inspect_image,
            png_meta::inspect_image_bytes,
            tavern::tavern_read,
            tavern::tavern_write,
            tavern::tavern_remove,
            tavern::tavern_open_dir,
            tavern::tavern_export_file,
            tavern::tavern_llm_chat,
            tavern::tavern_llm_cancel,
            tavern::tavern_llm_models,
            video::reapi_video_submit,
            video::reapi_video_task,
            video::reapi_publish_image,
            video::reapi_save_video,
            batch_lists::batch_library_load,
            batch_lists::batch_library_save,
            ruyi::ruyi_status,
            ruyi::ruyi_accounts,
            ruyi::ruyi_ensure,
            ruyi::ruyi_cache_firefox,
            ruyi::ruyi_open_browser,
            ruyi::ruyi_script_status,
            ruyi::ruyi_script_check,
            ruyi::ruyi_script_download,
            ruyi::ruyi_firefox_status,
            ruyi::ruyi_firefox_download,
            ruyi::ruyi_twitter_create,
            ruyi::ruyi_twitter_update,
            ruyi::ruyi_twitter_delete,
            ruyi::ruyi_twitter_refresh,
            ruyi::ruyi_twitter_open,
            ruyi::ruyi_pixiv_create,
            ruyi::ruyi_pixiv_update,
            ruyi::ruyi_pixiv_delete,
            ruyi::ruyi_pixiv_refresh,
            ruyi::ruyi_pixiv_open,
            ruyi::ruyi_pixiv_likes,
            ruyi::ruyi_pixiv_stats,
            ruyi::ruyi_pixiv_open_tab,
            ruyi::ruyi_clash_nodes,
            ruyi::ruyi_proxy_product_set,
            ruyi::ruyi_proxy_map,
            ruyi::ruyi_proxy_set,
            ruyi::ruyi_node_ip,
            ruyi::ruyi_exit_ip,
            ruyi::ruyi_nurture_start,
            ruyi::ruyi_nurture_cancel,
            ruyi::ruyi_nurture_stop,
            ruyi::ruyi_nurture_status,
        ])
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|_app, event| {
            if let tauri::RunEvent::Exit = event {
                ruyi::stop_if_spawned();
            }
        });
}
