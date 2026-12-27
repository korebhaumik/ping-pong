# PingPong

A small, fast, native HTTP client built with Rust and egui. No account, no telemetry, no cloud sync.

![PingPong showing a GET request and its formatted JSON response](docs/screenshots/response.png)

## Features

- **Requests:** edit params, headers, authorization, and JSON or text bodies.
- **Responses:** read formatted, foldable JSON with status, time, and size.
- **Collections:** organize, search, and reorder requests, and look back through history.
- **Variables:** reuse values with `{{name}}` across a workspace or a single collection.
- **Import and export:** paste a cURL command into the URL field, copy a request as cURL, or move collections as PingPong or Postman v2 JSON.

### Write and check JSON bodies

![A POST request with a validated JSON body](docs/screenshots/request-body.png)

### Autocomplete variables

![Variable suggestions appearing while typing in the URL field](docs/screenshots/variables.png)

## Run locally

You need [Rust](https://rustup.rs) 1.88 or newer. On macOS, also install Apple's Command Line Tools with `xcode-select --install`.

```sh
git clone https://github.com/korebhaumik/ping-pong.git
cd ping-pong
./run.sh
```

The first run takes longer while dependencies compile. PingPong is tested on macOS.

Your workspace, including any credentials you save, is stored as plain text on your device.

## License

[MIT](LICENSE). The bundled fonts include their own licenses in [`assets/fonts`](assets/fonts).
