import AVFoundation
import Foundation
import MPVUI
import UIKit
import WebKit

/// iOS native player bridge (M26 PoC).
///
/// The WebView owns the UI; MPVUI owns the video surface. The native view is
/// inserted directly below the WKWebView in the key window, and the webview is
/// made transparent so the picture shows through the player shell. Commands
/// arrive as `window.webkit.messageHandlers.kinetoNative.postMessage(...)`,
/// status is published back into `window.__kinetoStatus` for the OSC to poll.
///
/// No Tauri Swift module is imported: SwiftPM `MPVUI` + UIKit/WebKit only.
private final class KinetoNative: NSObject, WKScriptMessageHandler {
  static let shared = KinetoNative()

  private weak var webview: WKWebView?
  private weak var window: UIWindow?
  private var player: MPVPlayer?
  private var surface: MPVPlatformVideoPlayer?
  private var timer: Timer?
  private var installed = false

  nonisolated func userContentController(
    _ userContentController: WKWebViewConfiguration,
    didReceive message: WKScriptMessage
  ) {
    Task { @MainActor in self.handle(message) }
  }

  @MainActor
  private func scheduleInstall(_ attempt: Int = 0) {
    if installed { return }
    if let window = Self.keyWindow(), let webview = Self.findWebView(in: window) {
      webview.configuration.userContentController.add(self, name: "kinetoNative")
      webview.isOpaque = false
      webview.backgroundColor = .clear
      webview.scrollView.isOpaque = false
      webview.scrollView.backgroundColor = .clear
      self.webview = webview
      self.window = window
      installed = true
      return
    }
    // The WKWebView is created asynchronously by Tauri; retry for ~6s.
    if attempt < 20 {
      DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) { [weak self] in
        Task { @MainActor in self?.scheduleInstall(attempt + 1) }
      }
    }
  }

  @MainActor
  private func handle(_ message: WKScriptMessage) {
    guard let body = message.body as? [String: Any],
          let command = body["cmd"] as? String else { return }
    switch command {
    case "open":
      open(body)
    case "pause":
      if body["value"] as? Bool ?? true {
        player?.pause()
      } else {
        player?.play()
      }
    case "seek":
      if let seconds = body["seconds"] as? Double {
        player?.seek(to: .seconds(max(0, seconds)))
      }
    case "stop":
      stopPlayer()
    case "status":
      publishStatus()
    default:
      break
    }
  }

  @MainActor
  private func open(_ body: [String: Any]) {
    guard let source = body["url"] as? String,
          let url = URL(string: source),
          let window,
          let webview else { return }

    stopPlayer()

    let player = MPVPlayer()
    let surface = MPVPlatformVideoPlayer(player: player)
    surface.frame = window.bounds
    surface.autoresizingMask = [.flexibleWidth, .flexibleHeight]
    window.insertSubview(surface, belowSubview: webview)
    surface.activateRenderingSurface()

    self.player = player
    self.surface = surface

    let start = max(0, body["start"] as? Double ?? 0)
    player.load(url, playAutomatically: true, startTime: .seconds(start))

    if let subtitle = body["subtitle"] as? String,
       let subtitleUrl = URL(string: subtitle) {
      player.loadExternalSubtitle(subtitleUrl)
    }

    timer = Timer.scheduledTimer(withTimeInterval: 0.5, repeats: true) { [weak self] _ in
      Task { @MainActor in self?.publishStatus() }
    }
    publishStatus()
  }

  @MainActor
  private func stopPlayer() {
    timer?.invalidate()
    timer = nil
    surface?.detach()
    surface?.removeFromSuperview()
    surface = nil
    player?.stop()
    player = nil
  }

  @MainActor
  private func publishStatus() {
    guard let webview, let player else { return }
    let position = Self.seconds(player.position)
    let duration = Self.seconds(player.duration)
    let script = String(
      format: "window.__kinetoStatus={position:%.3f,duration:%.3f};",
      position, duration
    )
    webview.evaluateJavaScript(script) { _, _ in }
  }

  private static func seconds(_ value: Duration) -> Double {
    Double(value.components.seconds)
      + Double(value.components.attoseconds) / 1_000_000_000_000_000_000
  }

  @MainActor
  private static func keyWindow() -> UIWindow? {
    UIApplication.shared.connectedScenes
      .compactMap { $0 as? UIWindowScene }
      .flatMap { $0.windows }
      .first { $0.isKeyWindow }
  }

  @MainActor
  private static func findWebView(in view: UIView) -> WKWebView? {
    if let webview = view as? WKWebView { return webview }
    for subview in view.subviews {
      if let webview = findWebView(in: subview) { return webview }
    }
    return nil
  }
}

@_cdecl("kineto_swift_register")
public func kinetoSwiftRegister() {
  DispatchQueue.main.async {
    Task { @MainActor in KinetoNative.shared.scheduleInstall() }
  }
}
