# Tauri + React

This template should help get you started developing with Tauri and React in Vite.

## Recommended IDE Setup

- [VS Code](https://code.visualstudio.com/) + [Tauri](https://marketplace.visualstudio.com/items?itemName=tauri-apps.tauri-vscode) + [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer)


On npm run tauri dev

We must reload as there is a race condition where dev isn't finished loading them tauri tries to run giving th infamous white screen of death!


This sometimes means issues with styles and imports: `SyntaxError: Importing binding name 'default' cannot be resolved by star export entries.`

---
This App will aim to first utilise id3 metadta in audio files given. If all the data present does not give enough nutrition to the class, then we will source nutrition (data enhancement) from free music metadata APIs.