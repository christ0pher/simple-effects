# Assets (bevy_asset 0.20.1)

Crate docs: `$(src.sh path bevy_asset)/src/lib.rs` (module guide), `server/mod.rs`,
`loader.rs`, `io/source.rs`. Examples: `$BEVY/examples/asset/`.

Game data reaches the client as Bevy assets; the server reads content through `fl-data`
(resources built from the content db), not through `AssetServer`. Retail files are parsed by
`fl-formats` (plain Rust) inside an `AssetLoader`.

## Need → API

| Need | Bevy 0.20 API | Usage | Read |
|---|---|---|---|
| Load a file | `AssetServer::load(path) -> Handle<T>`; advanced: `load_builder()` (`.with_settings(..)`, `.override_unapproved()`, `.with_guard(..)`, `.load_untyped(..)`, `.load_erased(..)`). The many `load_*` variants of 0.18 are gone (since 0.19) | `MeshRegistry::request` | `examples/asset/asset_loading.rs`, `bevy_asset/src/server/mod.rs` |
| Asset storage | `Assets<T>` resource, `Handle<T>` (strong, refcounted), `AssetId<T>`, `UntypedHandle`; `Assets::add`, `get`, `get_mut` → `AssetMut<T>` (since 0.19: `Modified` only fires on real mutation). 0.20: `AssetId::invalid()` is deprecated, use `Option<AssetId<T>>` for "none" | `Assets<Mesh>`, `Assets<AppearanceFile>` | `bevy_asset/src/assets.rs`, `id.rs` |
| Own asset type | `#[derive(Asset, TypePath)]` (or `#[derive(Asset, Reflect)] #[reflect(Asset)]` for serializable handles), `App::init_asset::<T>()`, `register_asset_reflect` | `AppearanceFile` | `examples/asset/custom_asset.rs` |
| Parse a retail format | `impl AssetLoader { type Asset; type Settings; type Error; async fn load(&self, reader: &mut dyn Reader, settings, ctx: &mut LoadContext) }`, `fn extensions()`; `App::register_asset_loader(L)` / `init_asset_loader::<L>()`; sub-assets `LoadContext::add_labeled_asset`, `labeled_asset_scope`; dependencies `ctx.load_builder().load(path)` (was `ctx.loader()`), `read_asset_bytes` | `AppearanceLoader` (UTF archive → VMesh library) | `examples/asset/custom_asset.rs`, `bevy_asset/src/loader.rs` |
| Read retail data from its own root | `AssetSourceBuilder::new(\|\| Box::new(MyReader))` (`.with_watcher(..)` for hot reload), `App::register_asset_source(AssetSourceId::from("fl"), builder)` **before** `AssetPlugin`; paths `AssetPath::from(..).with_source(..)`; custom `AssetReader` (`read`, `read_meta`, `read_directory`, `is_directory`; `Reader::seekable` since 0.19) | `register_data_source`, `DATA_SOURCE`, `DataReader` (case-insensitive retail paths) | `examples/asset/custom_asset_reader.rs`, `extra_source.rs`, `bevy_asset/src/io/mod.rs` |
| Synthetic files in tests | in-memory reader (`bevy::asset::io::memory::{Dir, MemoryAssetReader}`) or our `DataFiles::with_file` | fl-client tests | `bevy_asset/src/io/memory.rs` |
| Load progress | `AssetServer::load_state(&h)` → `LoadState::{NotLoaded, Loading, Loaded, Failed(_)}`, `is_loaded`, `is_loaded_with_dependencies`, `recursive_dependency_load_state`; messages `AssetEvent::{Added, Modified, Removed, Unused, LoadedWithDependencies}` (`MessageReader<AssetEvent<T>>`); query filter `AssetChanged<T>` | `settled()` in `meshes.rs` | `examples/asset/multi_asset_sync.rs` |
| Folder | `AssetServer::load_folder` → `LoadedFolder` | | `examples/asset/asset_loading.rs` |
| Hot reload | feature `file_watcher` (or `AssetPlugin { watch_for_changes_override: Some(true), .. }`); a custom source needs `with_watcher` | dev only | `examples/asset/hot_asset_reloading.rs` |
| Ship small built-in files | `embedded_asset!(app, "file")`, `load_embedded_asset!` | shaders, UI icons we author | `examples/asset/embedded_asset.rs` |
| Generated assets | `Assets::add` from code (meshes built from VMesh) | `facegroup_mesh` → `Assets<Mesh>::add` | `examples/asset/generated_assets.rs`, `alter_mesh.rs` |
| Settings per load | `AssetLoader::Settings` + `load_builder().with_settings(..)`; `.meta` files (`AssetPlugin::meta_check`) | | `examples/asset/asset_settings.rs` |
| Save an asset at run time (new) | `AssetSaver`, `SavedAsset::from_asset`, `SavedAssetBuilder`, `save_using_saver` (spawn on `IoTaskPool`) | not for game state (that is SQLite) | `examples/asset/asset_saving.rs` |
| Approved paths | `AssetPlugin::unapproved_path_mode` (`UnapprovedPathMode::Forbid` default) | keep forbidding | `bevy_asset/src/lib.rs` |

## Rules for this repo

- Don't keep `Vec<u8>`/parsed copies of files in resources when `Assets<T>` can hold them;
  don't open files with `std::fs` in client systems. File access belongs in an `AssetReader`
  (our `DataReader`) or in `fl-import`.
- A request queue/ticket system on top of `AssetServer` is allowed when a spec rule fixes the
  order in which loaded files take effect (retail `MaterialLib`/VMesh load order, MSH-004:
  `MeshRegistry`). Note it in `implementation-notes.md`.
- A `HashMap`/`BTreeMap` of `Handle`s to dedupe meshes built from the same retail slice is a
  cache of handles, not an asset cache: fine.
- Tests on `MinimalPlugins` have no `AssetServer`: systems take `Option<Res<AssetServer>>` /
  `Option<ResMut<Assets<T>>>` and fall back (pattern in `PlaceholderAssets::from_world`).
