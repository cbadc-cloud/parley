# Parley

<p align="center">
  <img src="src-tauri/icons/128x128.png" alt="Parley Logo" width="80" height="80" />
</p>

<p align="center">
  <strong>Real-time AI coaching for sales and negotiation calls.</strong>
</p>

<p align="center">
  <a href="https://github.com/pathorsAI/parley/releases/latest"><img src="https://img.shields.io/github/v/release/pathorsAI/parley?label=release&color=2ea44f" alt="Latest release"></a>
  <a href="https://github.com/pathorsAI/parley/actions/workflows/release.yml"><img src="https://github.com/pathorsAI/parley/actions/workflows/release.yml/badge.svg" alt="Release Status"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-Apache_2.0-blue.svg" alt="License"></a>
  <a href="https://tauri.app/"><img src="https://img.shields.io/badge/built%20with-Tauri-blue.svg?style=flat&logo=tauri" alt="Tauri"></a>
  <img src="https://img.shields.io/badge/platform-macOS%20%7C%20Windows-lightgrey.svg" alt="Platform: macOS | Windows">
</p>

<p align="center">
  <img src="website/assets/showcase-hero.png" alt="Parley — live transcript, coach feed, and the intelligence board during a call" width="900" />
</p>

Note-takers tell you what happened in a call after it's over — when it's too late to change the outcome. Parley coaches you **while you can still act**: it listens to the meeting, flags what just happened, suggests what to say next, and tracks where the deal stands, live.

- 🎙️ **Coached, live** — a real-time feed of alerts and suggested replies, plus an intelligence board that extracts the state of the deal as you talk.
- 🌐 **In any language** — speak your language; the meeting hears the other one, through Parley's own virtual microphone.
- 📼 **Debriefed, after** — commitments, missed moments, and a delivery scorecard for the next round.
- 🗂️ **Remembered, between** — an account workspace that turns every call into durable intelligence: people, deal threads, and what you've learned about each side.

**Local-first, bring your own keys.** Audio and transcripts go directly to the STT and LLM providers *you* configure (Claude, OpenAI, Gemini, Soniox, Deepgram, …). No Pathors proxy, no telemetry, everything stored on your machine.

> [!NOTE]
> **macOS and Windows.** System audio is captured with a Core Audio process tap on macOS and a WASAPI loopback client on Windows. The one feature that differs is live voice translation *into* a meeting: macOS ships its own CoreAudio virtual-microphone driver, while Windows needs the free [VB-CABLE](https://vb-audio.com/Cable/) installed once (Parley detects it and links you there). See [Windows notes](#-windows-notes).

---

## 📥 Install

Download the latest build from the [**Releases page**](https://github.com/pathorsAI/parley/releases/latest), open the `.dmg`, and drag **Parley** into Applications. Builds are signed and notarized — no Gatekeeper hoops.

Then paste your API keys in **Settings**: one STT provider for transcription, one LLM for coaching. For live translation, add a Gemini key and install the Parley Microphone with one click.

---

## 🎙️ During the call

<p align="center">
  <img src="website/assets/showcase-transcript.png" alt="Live diarized transcript with speaker labels" width="820" />
</p>

Parley captures both sides — your mic and the meeting's system audio — and transcribes them live, diarized as `me` / `them`.

On top of the transcript, the **coach feed** raises evaluation alerts (negotiation risk, qualification gaps, red flags, or your own rubric), each with a drill-down into *how to reply*. Ask it anything from the input bar and get answers grounded in the conversation so far.

<p align="center">
  <img src="website/assets/showcase-eval.png" alt="Evaluation playbooks and extracted findings" width="820" />
</p>

While the feed tells you *what just happened*, the **intelligence board** tells you *where the deal stands*. Tell Parley what kind of meeting this is and it extracts the structured state as you talk:

| Meeting type | What the board tracks |
|---|---|
| ⚖️ **Negotiation** | Every number said and by whom, the concession ratio between sides, agreed vs. open terms |
| 🤝 **Sales** | Budget / timeline / decision-maker signals, objections answered vs. still open, commitments, competitor mentions |
| 🚀 **Partnership** | A live *they-have × they-need* map, concrete mutual-leverage proposals, give/get balance |

Plus an auto-checked agenda and live delivery nudges (pace, pitch, pauses) measured on your mic only.

---

## 🌐 Live voice translation

Speak Mandarin; the meeting hears English — live, in 70+ languages, with your intonation preserved.

Flip one switch and your side of the call runs through Gemini speech-to-speech translation, out through the **Parley Microphone** — a signed CoreAudio virtual mic that installs with one click. Select it as your mic in Google Meet, Zoom, or Teams, and the translation is what they hear. The other side stays on your regular transcription pipeline, and the bilingual transcript feeds the coach like any other meeting.

A slim **interpreter strip** shows the live original → translation line, a running cost ticker, and a pause switch; a standalone **quick interpreter** window covers in-person conversations.

---

## 📼 After the call

<p align="center">
  <img src="website/assets/showcase-study.png" alt="The report: debrief, commitments, action items, and intel on one scroll" width="820" />
</p>

Stopping a meeting lands on its debrief. Any recording — just finished, from history, or dragged in as an audio file — opens in two views:

- **Report** — one scroll: the debrief with clickable timestamps, both sides' commitments, action items, the intelligence board's final state, and your delivery scorecard (measured pace, talk share, filler sounds).
- **Replay** — the full player: scrub to any moment and re-run the analysis *as of that point*, review the other side's moves and your missed moments side-by-side with the transcript, and ask anything about the call from a drawer that follows you across tabs.

Everything generates once and saves with the recording — reopen it a month later and the whole report loads instantly, no extra LLM calls. Plus **LLM speaker re-attribution** fixes diarization drift by conversational context.

---

## 🗂️ Between calls

<p align="center">
  <img src="website/assets/showcase-accounts.png" alt="The account workspace: company switcher, deal threads and intel cards, stakeholder rail" width="820" />
</p>

Deals span many calls; Parley remembers what each one taught you. The **account workspace** keeps a living dossier per company:

- **Intel cards** — atomic facts across nine categories (stances, leverage, goals, risks, red lines, competitors, next moves, open questions, relationships), each with its source quote, confidence level, and freshness. Conflicting intel surfaces in a triage queue instead of silently overwriting.
- **Deal threads** — each negotiation or opportunity tracked on a pipeline (discovery → demo → proposal → negotiation → closing) with stage guides for what to collect next.
- **Stakeholder map** — who's the economic buyer, who's your champion, who blocks, and who influences whom.
- **The loop closes both ways** — after a call, one review pass files what the meeting revealed into the dossier; before the next one, a single click assembles a briefing and loads the stage's open questions into your agenda. Red-line cards automatically arm as live alerts when a meeting with that company starts.

---

## 🔒 Privacy

Conversation content is sensitive, so Parley runs straight from your machine:

- **Direct connections** — audio and transcripts go only to the providers you configure, under your own keys.
- **Local storage** — recordings, transcripts, and templates stay in your local app directory.
- **No telemetry** — nothing tracked, collected, or uploaded.

---

## 🎁 Also in the box

- **Voice typing** — system-wide push-to-talk dictation in any app, using your configured STT provider. Hold a key (default <kbd>Option+Space</kbd>), speak, release — the text pastes into the frontmost app.
- **Built-in MCP server** — connect Claude (or any MCP client) to the live meeting: read the transcript, manage agenda TODOs, edit the timeline analysis.
- **Traditional Chinese** — full zh-TW UI and on-the-fly conversion of transcribed text.

---

## 🪟 Windows notes

Everything works the same as macOS except where the platforms genuinely differ:

| | macOS | Windows |
|---|---|---|
| **System audio ("them")** | Core Audio process tap | WASAPI loopback on the default output device |
| **Permission to capture it** | "System Audio Recording" TCC grant | none needed |
| **Microphone permission** | TCC prompt | Settings → Privacy → Microphone (Parley links you there) |
| **Translation into a meeting** | bundled Parley Microphone driver | install [VB-CABLE](https://vb-audio.com/Cable/) once, then pick `CABLE Output` as your mic in Meet/Zoom |
| **Push-to-talk hold key** | fn / right ⌥⌘⌃ via event tap | right Alt / Win / Ctrl via a low-level keyboard hook (`fn` isn't visible to Windows) |
| **Voice-typing auto-paste** | ⌘V via Accessibility | Ctrl+V via `SendInput`, no permission needed |

Two things to know:

- **The installer is unsigned.** SmartScreen shows "Windows protected your PC" on first run — *More info → Run anyway*. Signing needs an OV/EV certificate.
- **Whatever you hear, Parley hears.** Loopback captures the default output device, so if you switch outputs mid-meeting, restart the meeting to follow it.

## 🛠️ Build from source

Requires **Rust** (stable) and **Bun** (or Node.js). On Windows you also need the **Visual Studio Build Tools** (C++ workload) and **WebView2** (preinstalled on Windows 11 and current Windows 10):

```bash
git clone https://github.com/pathorsAI/parley.git
cd parley
bun install
bun run tauri dev
```

Fetch the ONNX Runtime used by speaker diarization (once, before the first build):

```bash
bash src-tauri/scripts/fetch-onnxruntime.sh
```

```powershell
pwsh -File src-tauri/scripts/fetch-onnxruntime.ps1
```

*(macOS, optional)* Build and install the virtual-microphone driver for translation into meetings:

```bash
cd virtual-mic && ./build.sh && ./install-dev.sh
```

---

## 🤝 Contributing

Contributions are welcome! See [CONTRIBUTING.md](CONTRIBUTING.md) for how to report bugs, suggest features, and submit pull requests.

## 📄 License

Licensed under the [Apache License 2.0](LICENSE). Copyright 2026 Pathors AI.
