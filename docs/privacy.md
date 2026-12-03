# Privacy policy

This policy describes the Xhape desktop application. It does not cover third-party websites or services that you choose to use with it.

## Projects and local data

Xhape works with projects and media on your computer. A `.xhape` project can contain show information, notes, file paths and embedded media. Most imported media remains linked by path; generated speech is embedded when the project is saved. Xhape also stores preferences, recent project paths, recovery data and caches locally. Generated and imported voice recordings and their associated dialogue may be retained locally for recovery and undo. Files you save or collect to a shared folder or network drive are subject to that location's access controls.

Xhape can use audio and video input devices when you select them. Recordings and project contents remain under your control; sharing a project or recording may disclose its contents and linked paths.

## Network connections

- **Updates:** Opening About automatically checks GitHub Releases for an update. Installing an available update downloads it from the release location. GitHub and any download host receive normal connection information, such as your IP address. See [GitHub's privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).
- **ElevenLabs:** If you use the voice operator with your own API key, loading voices sends the key to ElevenLabs. Generating speech sends the key, selected voice identifier, model and text to ElevenLabs; pronunciation text is sent when supplied. ElevenLabs returns generated audio. Requests go directly to ElevenLabs and are subject to its [privacy policy](https://elevenlabs.io/privacy). Avoid submitting sensitive text unless you intend to share it with that service. The key is stored in the system credential store, or in memory for the session if you choose that option; it can be deleted in Preferences. It is not included in projects or diagnostic exports. See [Voice operator](https://xhape.app/docs/voice-operator).
- **Show networking:** If configured, OSC cues and feedback, Art-Net or sACN lighting, and remote-control responses send show data to network destinations or broadcast addresses. Enabled OSC and Art-Net inputs receive messages from the network. Ableton Link, when enabled in a show, discovers peers on the local network and exchanges timing information. Other systems on the network may receive this traffic. See [Remote control](https://xhape.app/docs/remote-control), [DMX lighting](https://xhape.app/docs/dmx-lighting) and [VJ mode](https://xhape.app/docs/vj-mode#ableton-link).

Xhape does not include an analytics service or automatically upload diagnostic logs. Network services receive connection information as part of normal communication. Their own privacy policies and retention practices apply.

## Logs and diagnostics

Xhape writes rotating logs on the computer to help diagnose problems. Logs may include project and media paths, device names, errors, transport activity, and app and system information. Rotated logs older than 14 days are removed at startup; current logs and other files can remain longer. Help > Export diagnostics creates a local ZIP containing logs and a system and device report. Xhape does not send this ZIP automatically: review it before choosing to share it. See [Logging and diagnostics](https://xhape.app/docs/diagnostics) for locations and contents.

## Your choices and contact

You can manage or delete your projects, media, logs and other local application data using your operating system. Deleting a project does not necessarily delete linked media or retained voice recordings. You can avoid the online features above and disable configured show networking; opening About initiates an update check.

For privacy questions, contact the project through its [GitHub repository](https://github.com/Blad3Mak3r/xhape). GitHub issues are public, so do not include sensitive information in an issue.
